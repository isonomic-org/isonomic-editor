// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normalization as a store runs it: after local transactions, after
//! merges of concurrent edits, and on documents that start empty.

mod common;

use std::sync::Arc;

use common::{Session, sync};
use editor_blocks::{normalizer, standard_registry};
use editor_model::*;
use editor_store::Store;

fn tx(ops: Vec<Op>) -> Transaction {
    Transaction { ops, selection: None, intent: Intent::Command }
}

fn set_kind(id: BlockId, kind: &str) -> Op {
    Op::SetKind { id, kind: BlockKind::new(kind) }
}

/// Appends a block of `kind` under `parent`.
fn add(s: &mut Session, parent: Option<BlockId>, kind: &str) -> BlockId {
    let index = s.doc().children(parent).len();
    add_at(s, parent, index, kind)
}

fn add_at(s: &mut Session, parent: Option<BlockId>, index: usize, kind: &str) -> BlockId {
    let id = s.store.ids().next_id();
    let block = BlockDraft::new(id, kind);
    s.store.apply(&tx(vec![Op::InsertBlock { parent, index, block }]), None).unwrap();
    id
}

fn violations(doc: &Document) -> Vec<String> {
    let mut out = Vec::new();
    match doc.root().last().and_then(|id| doc.get(*id)) {
        None => out.push("no blocks".to_owned()),
        Some(last) if !last.content.has_text() => out.push("last block has no text".to_owned()),
        Some(_) => {}
    }
    for id in doc.flat() {
        let block = doc.get(id).unwrap();
        if let Some(parent) = doc.parent(id).and_then(|parent| doc.get(parent))
            && !doc.registry().allows_child(&parent.kind, &block.kind)
        {
            out.push(format!("{} under {}", block.kind.as_str(), parent.kind.as_str()));
        }
    }
    out
}

/// Exchanges updates until neither side has anything new, and checks
/// that this takes a bounded number of rounds.
fn settle(a: &mut Session, b: &mut Session) {
    for _ in 0..6 {
        sync(a, b);
        if a.store.version() == b.store.version() {
            let version = a.store.version();
            sync(a, b);
            assert_eq!(a.store.version(), version, "a settled pair makes no more repairs");
            assert_eq!(b.store.version(), version, "a settled pair makes no more repairs");
            return;
        }
    }
    panic!("the replicas keep repairing each other's repairs");
}

fn assert_same_and_valid(a: &Session, b: &Session) {
    let (x, y) = (a.doc(), b.doc());
    assert_eq!(x.flat(), y.flat());
    assert_eq!(a.markdown(), b.markdown());
    for id in x.flat() {
        assert_eq!(x.parent(id), y.parent(id));
        assert_eq!(x.get(id).unwrap().kind, y.get(id).unwrap().kind);
    }
    assert_eq!(violations(&x), [] as [String; 0]);
}

#[test]
fn an_empty_store_gets_its_paragraph_from_any_transaction() {
    let mut store = Store::new(Arc::new(standard_registry()), 1);
    store.set_normalizer(normalizer());
    assert!(store.snapshot().is_empty());
    let changes = store.apply(&tx(Vec::new()), None).unwrap();
    let doc = store.snapshot();
    assert_eq!(doc.len(), 1);
    assert_eq!(changes.added, doc.root());
    assert!(doc.get(doc.root()[0]).unwrap().kind.is(kinds::PARAGRAPH));
    let again = store.apply(&tx(Vec::new()), None).unwrap();
    assert!(again.is_empty());
    assert_eq!(store.snapshot().len(), 1);
}

#[test]
fn a_valid_transaction_adds_no_repairs() {
    let mut s = Session::new(1);
    let first = s.block(0);
    let version = s.store.version();
    let changes = s.store.apply(&tx(vec![set_kind(first, kinds::QUOTE)]), None).unwrap();
    assert_eq!(changes.changed, [first]);
    assert!(changes.added.is_empty() && changes.moved.is_empty() && changes.removed.is_empty());
    assert_ne!(s.store.version(), version);
    // Importing what a replica already has changes and repairs nothing.
    let mut other = Session::join(&s, 2);
    let version = other.store.version();
    let update = s.store.export_snapshot().unwrap();
    assert!(other.store.import(&update).unwrap().is_empty());
    assert_eq!(other.store.version(), version);
}

#[test]
fn removing_every_block_leaves_one_paragraph_and_undo_brings_them_back() {
    let mut s = Session::new(1);
    let third = s.block(0);
    let first = add_at(&mut s, None, 0, kinds::PARAGRAPH);
    let second = add_at(&mut s, None, 1, kinds::DIVIDER);
    assert_eq!(s.doc().root(), [first, second, third]);
    let ops = [first, second, third].map(|id| Op::RemoveBlock { id }).to_vec();
    let changes = s.store.apply(&tx(ops), None).unwrap();
    assert_eq!(changes.added.len(), 1);
    assert_eq!(s.doc().root(), changes.added);
    assert!(s.undo());
    assert_eq!(s.doc().root(), [first, second, third]);
    assert_eq!(violations(&s.doc()), [] as [String; 0]);
    assert!(s.redo());
    assert_eq!(s.doc().len(), 1);
    assert_eq!(violations(&s.doc()), [] as [String; 0]);
}

#[test]
fn converting_a_parent_lifts_its_children_and_undo_puts_them_back() {
    let mut s = Session::new(1);
    let parent = s.block(0);
    let one = add(&mut s, Some(parent), kinds::PARAGRAPH);
    let deep = add(&mut s, Some(one), kinds::TODO);
    let two = add(&mut s, Some(parent), kinds::DIVIDER);
    let tail = add(&mut s, None, kinds::PARAGRAPH);
    s.store.apply(&tx(vec![set_kind(parent, kinds::HEADING)]), None).unwrap();
    assert_eq!(s.doc().root(), [parent, one, two, tail]);
    assert_eq!(s.doc().children(Some(one)), [deep]);
    assert!(s.undo());
    assert_eq!(s.doc().root(), [parent, tail]);
    assert_eq!(s.doc().children(Some(parent)), [one, two]);
    assert_eq!(violations(&s.doc()), [] as [String; 0]);
}

#[test]
fn a_child_added_while_its_parent_stops_taking_children_is_lifted_on_both_sides() {
    let mut a = Session::new(1);
    let parent = a.block(0);
    let moved = add(&mut a, None, kinds::PARAGRAPH);
    let mut b = Session::join(&a, 2);
    let fresh = a.store.ids().next_id();
    let block = BlockDraft::new(fresh, kinds::PARAGRAPH);
    a.store
        .apply(
            &tx(vec![
                Op::MoveBlock { id: moved, parent: Some(parent), index: 0 },
                Op::InsertBlock { parent: Some(parent), index: 1, block },
            ]),
            None,
        )
        .unwrap();
    b.store.apply(&tx(vec![set_kind(parent, kinds::HEADING)]), None).unwrap();
    settle(&mut a, &mut b);
    assert_same_and_valid(&a, &b);
    assert_eq!(a.doc().root(), [parent, moved, fresh]);
}

#[test]
fn a_parent_turned_into_a_divider_at_the_end_is_repaired_on_both_sides() {
    let mut a = Session::new(1);
    let parent = a.block(0);
    let mut b = Session::join(&a, 2);
    let child = add(&mut a, Some(parent), kinds::DIVIDER);
    b.store.apply(&tx(vec![set_kind(parent, kinds::DIVIDER)]), None).unwrap();
    settle(&mut a, &mut b);
    assert_same_and_valid(&a, &b);
    let doc = a.doc();
    assert_eq!(doc.root()[..2], [parent, child]);
    assert!(doc.children(Some(parent)).is_empty());
}

#[test]
fn both_sides_ending_the_document_without_text_converge() {
    let mut a = Session::new(1);
    let last = a.block(0);
    let mut b = Session::join(&a, 2);
    a.store.apply(&tx(vec![set_kind(last, kinds::DIVIDER)]), None).unwrap();
    b.store.apply(&tx(vec![set_kind(last, kinds::TABLE_OF_CONTENTS)]), None).unwrap();
    settle(&mut a, &mut b);
    assert_same_and_valid(&a, &b);
    assert_eq!(a.doc().root()[0], last);
}

#[test]
fn both_sides_emptying_the_document_converge() {
    let mut a = Session::new(1);
    let only = a.block(0);
    let mut b = Session::join(&a, 2);
    a.store.apply(&tx(vec![Op::RemoveBlock { id: only }]), None).unwrap();
    b.store.apply(&tx(vec![Op::RemoveBlock { id: only }]), None).unwrap();
    settle(&mut a, &mut b);
    assert_same_and_valid(&a, &b);
    assert!(!a.doc().contains(only));
}

#[test]
fn a_last_block_removed_while_the_other_side_types_in_it_still_ends_in_text() {
    let mut a = Session::new(1);
    let last = a.block(0);
    let divider = add_at(&mut a, None, 0, kinds::DIVIDER);
    assert_eq!(a.doc().root(), [divider, last]);
    let mut b = Session::join(&a, 2);
    a.store.apply(&tx(vec![Op::RemoveBlock { id: last }]), None).unwrap();
    b.selection = Selection::caret(last, 0);
    b.type_text("still here");
    settle(&mut a, &mut b);
    assert_same_and_valid(&a, &b);
    let doc = a.doc();
    assert!(!doc.contains(last), "the removal wins over the typing");
    assert_eq!(doc.root()[0], divider);
    assert_eq!(doc.len(), 2, "one paragraph replaces the removed one");
}

#[test]
fn a_block_moved_into_a_parent_that_was_removed_leaves_a_valid_document() {
    let mut a = Session::new(1);
    let parent = a.block(0);
    let divider = add_at(&mut a, None, 0, kinds::DIVIDER);
    let moved = add(&mut a, None, kinds::PARAGRAPH);
    assert_eq!(a.doc().root(), [divider, parent, moved]);
    let mut b = Session::join(&a, 2);
    a.store
        .apply(&tx(vec![Op::MoveBlock { id: moved, parent: Some(parent), index: 0 }]), None)
        .unwrap();
    b.store.apply(&tx(vec![Op::RemoveBlock { id: parent }]), None).unwrap();
    settle(&mut a, &mut b);
    assert_same_and_valid(&a, &b);
    assert!(a.doc().contains(divider));
}

#[test]
fn blocks_moved_into_each_other_converge() {
    let mut a = Session::new(1);
    let one = a.block(0);
    let two = add(&mut a, None, kinds::PARAGRAPH);
    let mut b = Session::join(&a, 2);
    a.store.apply(&tx(vec![Op::MoveBlock { id: one, parent: Some(two), index: 0 }]), None).unwrap();
    b.store
        .apply(
            &tx(vec![
                Op::MoveBlock { id: two, parent: Some(one), index: 0 },
                set_kind(one, kinds::HEADING),
            ]),
            None,
        )
        .unwrap();
    settle(&mut a, &mut b);
    assert_same_and_valid(&a, &b);
    assert_eq!(a.doc().len(), 2);
}

#[test]
fn a_replica_opened_from_another_makes_no_repairs_of_its_own() {
    let mut a = Session::new(1);
    let heading = add(&mut a, None, kinds::HEADING);
    let first = a.block(0);
    add(&mut a, Some(first), kinds::DIVIDER);
    add(&mut a, None, kinds::CODE);
    let mut b = Session::join(&a, 2);
    let version = b.store.version();
    assert_eq!(version, a.store.version());
    // An edit that keeps the document valid adds only itself.
    b.selection = Selection::caret(heading, 0);
    b.type_text("x");
    settle(&mut a, &mut b);
    assert_same_and_valid(&a, &b);
    assert_eq!(a.doc().len(), 4);
}

#[test]
fn an_update_from_a_replica_that_does_not_repair_is_repaired_on_arrival() {
    let mut a = Session::new(1);
    let first = a.block(0);
    let bytes = a.store.export_snapshot().unwrap();
    // The second replica runs no normalization of its own.
    let mut b = Store::open(Arc::new(standard_registry()), 2, &bytes).unwrap();
    let ids: Vec<BlockId> = (0..4).map(|_| b.ids().next_id()).collect();
    let [heading, child, deep, rule] = ids[..] else { unreachable!() };
    let insert = |parent, index, id, kind| Op::InsertBlock {
        parent,
        index,
        block: BlockDraft::new(id, kind),
    };
    b.apply(
        &tx(vec![
            insert(None, 1, heading, kinds::HEADING),
            insert(Some(heading), 0, child, kinds::CODE),
            insert(Some(child), 0, deep, kinds::PARAGRAPH),
            insert(Some(deep), 0, rule, kinds::DIVIDER),
            Op::RemoveBlock { id: first },
        ]),
        None,
    )
    .unwrap();
    assert_eq!(b.snapshot().root(), [heading]);
    let update = b.export_since(&a.store.version()).unwrap();
    let changes = a.store.import(&update).unwrap();
    let doc = a.doc();
    assert_eq!(violations(&doc), [] as [String; 0]);
    assert_eq!(doc.root(), [heading, child, deep]);
    assert_eq!(doc.children(Some(deep)), [rule]);
    assert_eq!(changes.removed, [first]);
    // The repairs travel back like any other edit.
    let back = a.store.export_since(&b.version()).unwrap();
    b.import(&back).unwrap();
    assert_eq!(b.snapshot().flat(), doc.flat());
    assert_eq!(b.version(), a.store.version());
}

/// A store that makes no repairs of its own, to send a document that
/// needs them.
fn plain(kind: &str, parent: Option<BlockId>, store: &mut Store) -> BlockId {
    let id = store.ids().next_id();
    let index = store.snapshot().children(parent).len();
    let block = BlockDraft::new(id, kind);
    store.apply(&tx(vec![Op::InsertBlock { parent, index, block }]), None).unwrap();
    id
}

#[test]
fn a_refused_repair_is_made_by_a_later_import_that_touches_other_blocks() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let registry = Arc::new(standard_registry());
    let mut a = Store::new(registry.clone(), 1);
    let parent = plain(kinds::PARAGRAPH, None, &mut a);
    let child = plain(kinds::PARAGRAPH, Some(parent), &mut a);
    let tail = plain(kinds::PARAGRAPH, None, &mut a);
    let mut b = Store::open(registry, 2, &a.export_snapshot().unwrap()).unwrap();
    // The real repairs, refused by the model while `refuse` is set.
    let refuse = Arc::new(AtomicBool::new(true));
    let mut inner = normalizer();
    let flag = refuse.clone();
    b.set_normalizer(Box::new(move |doc, changes, ids| {
        let mut repairs = inner(doc, changes, ids);
        if flag.load(Ordering::SeqCst) && !repairs.is_empty() {
            repairs.push(Op::RemoveBlock { id: BlockId(u128::MAX) });
        }
        repairs
    }));

    a.apply(&tx(vec![set_kind(parent, kinds::HEADING)]), None).unwrap();
    b.import(&a.export_since(&b.version()).unwrap()).unwrap();
    assert!(b.repair_error().is_some());
    assert_eq!(b.snapshot().children(Some(parent)), [child]);
    // Nothing is retried while the repair is still refused.
    let edit = |a: &mut Store, at: usize| {
        let op = Op::ReplaceText { id: tail, range: at..at, with: InlineText::plain("x") };
        a.apply(&tx(vec![op]), None).unwrap();
    };
    edit(&mut a, 0);
    b.import(&a.export_since(&b.version()).unwrap()).unwrap();
    assert!(b.repair_error().is_some());

    // The next import touches only `tail`; the repair is made anyway,
    // and reported once.
    refuse.store(false, Ordering::SeqCst);
    edit(&mut a, 1);
    let changes = b.import(&a.export_since(&b.version()).unwrap()).unwrap();
    assert!(b.repair_error().is_none());
    assert_eq!(violations(&b.snapshot()), [] as [String; 0]);
    assert_eq!(b.snapshot().root(), [parent, child, tail]);
    assert_eq!(changes.moved, [child]);
    assert_eq!(changes.changed, [tail]);
    assert!(changes.added.is_empty() && changes.removed.is_empty());
    // Settled: a further import repairs nothing.
    edit(&mut a, 2);
    let changes = b.import(&a.export_since(&b.version()).unwrap()).unwrap();
    assert_eq!(changes.changed, [tail]);
    assert!(changes.moved.is_empty() && b.repair_error().is_none());
    // The other replica takes the repair as it was made.
    a.import(&b.export_since(&a.version()).unwrap()).unwrap();
    assert_eq!(a.version(), b.version());
    assert_eq!(a.snapshot().root(), [parent, child, tail]);
}
