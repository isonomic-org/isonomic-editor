// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Undo and redo leave a valid document, as every other change does.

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

/// Exchanges updates until neither side has anything new.
fn settle(a: &mut Session, b: &mut Session) {
    for _ in 0..6 {
        sync(a, b);
        if a.store.version() == b.store.version() {
            return;
        }
    }
    panic!("the replicas keep repairing each other's repairs");
}

const NONE: [String; 0] = [];

#[test]
fn undoing_the_first_block_leaves_a_block_to_type_in() {
    let mut s = Session::new(1);
    assert!(s.undo());
    assert_eq!(violations(&s.doc()), NONE);
    assert!(!s.store.can_undo(), "the repair is no undo step");
    // Redo puts the block back; the document stays valid.
    assert!(s.redo());
    assert_eq!(violations(&s.doc()), NONE);
}

#[test]
fn undo_after_a_merge_lifts_a_child_its_parent_refuses() {
    let mut a = Session::new(1);
    let parent = a.block(0);
    let child = add(&mut a, Some(parent), kinds::PARAGRAPH);
    add(&mut a, None, kinds::PARAGRAPH);
    let mut b = Session::join(&a, 2);
    // One side lifts the child out; the other, seeing that, turns the
    // parent into a heading. Undoing the lift must not break the rule.
    a.store.apply(&tx(vec![Op::MoveBlock { id: child, parent: None, index: 1 }]), None).unwrap();
    settle(&mut a, &mut b);
    b.store.apply(&tx(vec![set_kind(parent, kinds::HEADING)]), None).unwrap();
    settle(&mut a, &mut b);
    assert!(a.undo());
    assert_eq!(violations(&a.doc()), NONE);
    assert!(a.doc().contains(child), "an illegal child is lifted, not deleted");
    settle(&mut a, &mut b);
    assert_eq!(violations(&b.doc()), NONE);
    assert_eq!(a.markdown(), b.markdown());
}

#[test]
fn redo_after_a_merge_lifts_a_child_its_parent_refuses() {
    let mut a = Session::new(1);
    let parent = a.block(0);
    let child = add(&mut a, None, kinds::PARAGRAPH);
    let mut b = Session::join(&a, 2);
    a.store
        .apply(&tx(vec![Op::MoveBlock { id: child, parent: Some(parent), index: 0 }]), None)
        .unwrap();
    assert!(a.undo());
    settle(&mut a, &mut b);
    b.store.apply(&tx(vec![set_kind(parent, kinds::HEADING)]), None).unwrap();
    settle(&mut a, &mut b);
    assert!(a.redo());
    assert_eq!(violations(&a.doc()), NONE);
    assert!(a.doc().contains(child));
    settle(&mut a, &mut b);
    assert_eq!(violations(&b.doc()), NONE);
}

#[test]
fn undo_and_redo_of_text_stay_valid_and_read_only_what_changed() {
    let mut s = Session::new(1);
    s.type_text("one");
    s.enter();
    s.type_text("two");
    let reads = s.store.full_reads();
    assert!(s.undo());
    assert!(s.redo());
    assert!(s.undo());
    assert_eq!(violations(&s.doc()), NONE);
    assert_eq!(s.text(0), "one");
    assert_eq!(s.store.full_reads(), reads, "text undo re-reads only what changed");
}

#[test]
fn an_unrecorded_transaction_is_no_undo_step() {
    let mut store = Store::new(Arc::new(standard_registry()), 1);
    store.set_normalizer(normalizer());
    let first = store.ids().next_id();
    let block = BlockDraft::new(first, kinds::PARAGRAPH);
    store.apply_unrecorded(&tx(vec![Op::InsertBlock { parent: None, index: 0, block }])).unwrap();
    assert!(!store.can_undo());
    assert!(store.undo().is_none());
    // A later step undoes back to the unrecorded one and no further.
    let edit = Op::ReplaceText { id: first, range: 0..0, with: InlineText::plain("hi") };
    store.apply(&tx(vec![edit]), None).unwrap();
    assert!(store.undo().is_some());
    let doc = store.snapshot();
    assert_eq!(doc.root(), [first]);
    assert_eq!(doc.get(first).unwrap().content.text(), "");
    assert!(!store.can_undo());
}

#[test]
fn a_change_after_an_import_or_undo_without_repairs_is_its_own_step() {
    let mut a = Session::new(1);
    a.type_text("one");
    let mut b = Session::join(&a, 2);
    b.enter();
    b.type_text("two");
    // An import that needs no repair, then a local edit: undo takes
    // back the edit only.
    sync(&mut a, &mut b);
    let synced = a.markdown();
    add(&mut a, None, kinds::QUOTE);
    assert!(a.undo());
    assert_eq!(a.markdown(), synced);
    // The same after an undo that needs no repair.
    add(&mut a, None, kinds::QUOTE);
    assert!(a.undo());
    add(&mut a, None, kinds::CODE);
    assert!(a.undo());
    assert_eq!(a.markdown(), synced);
}

#[test]
fn a_change_after_a_repairing_undo_undoes_alone() {
    let mut s = Session::new(1);
    assert!(s.undo());
    let repaired = s.markdown();
    s.selection = Selection::caret(s.block(0), 0);
    s.type_text("kept");
    assert!(s.undo());
    assert_eq!(s.markdown(), repaired);
    assert_eq!(violations(&s.doc()), NONE);
}

#[test]
fn a_repair_after_undo_keeps_the_redo_and_redo_undo_redo_holds() {
    let mut a = Session::new(1);
    let parent = a.block(0);
    let child = add(&mut a, Some(parent), kinds::PARAGRAPH);
    add(&mut a, None, kinds::PARAGRAPH);
    let mut b = Session::join(&a, 2);
    a.store.apply(&tx(vec![Op::MoveBlock { id: child, parent: None, index: 1 }]), None).unwrap();
    settle(&mut a, &mut b);
    b.store.apply(&tx(vec![set_kind(parent, kinds::HEADING)]), None).unwrap();
    settle(&mut a, &mut b);
    let merged = a.markdown();
    // This undo needs a repair; the repair is no step of its own and
    // takes nothing from the redo.
    assert!(a.undo());
    assert!(a.store.can_redo(), "the repair keeps the redo");
    for _ in 0..2 {
        assert!(a.redo());
        assert_eq!(a.markdown(), merged, "redo gives back the merged document");
        assert_eq!(a.doc().parent(child), None);
        assert!(a.undo());
        assert_eq!(violations(&a.doc()), NONE);
        assert!(a.doc().contains(child));
        assert!(a.store.can_redo());
    }
    assert!(a.redo());
    settle(&mut a, &mut b);
    assert_eq!(a.markdown(), b.markdown());
    assert_eq!(violations(&b.doc()), NONE);
}
