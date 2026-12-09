// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Anchors through splits made on another replica: an anchor in the
//! text a split moves follows it into its new block.

use std::sync::Arc;

use editor_model::*;
use editor_store::Store;

fn registry() -> Arc<Registry> {
    let mut registry = Registry::new();
    registry
        .register(BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any))
        .unwrap();
    Arc::new(registry)
}

fn tx(ops: Vec<Op>) -> Transaction {
    Transaction { ops, selection: None, intent: Intent::Command }
}

fn replace(id: BlockId, range: std::ops::Range<usize>, text: &str) -> Op {
    Op::ReplaceText { id, range, with: InlineText::plain(text) }
}

/// A store with one paragraph, and a second replica of it.
fn pair(text: &str) -> (Store, Store, BlockId) {
    let mut one = Store::new(registry(), 1);
    let id = one.ids().next_id();
    let draft = BlockDraft::new(id, kinds::PARAGRAPH).text(InlineText::plain(text));
    one.apply(&tx(vec![Op::InsertBlock { parent: None, index: 0, block: draft }]), None).unwrap();
    let two = Store::open(registry(), 2, &one.export_snapshot().unwrap()).unwrap();
    (one, two, id)
}

/// Splits `id` at `at` in `store` as Enter does: the tail goes into a
/// new paragraph after it. Returns the new block.
fn split(store: &mut Store, id: BlockId, at: usize) -> BlockId {
    let doc = store.snapshot();
    let text = doc.get(id).unwrap().content.text().to_owned();
    let index = doc.index_in_parent(id).unwrap();
    let new = store.ids().next_id();
    let tail = BlockDraft::new(new, kinds::PARAGRAPH).text(InlineText::plain(&text[at..]));
    let ops = vec![
        replace(id, at..text.len(), ""),
        Op::InsertBlock { parent: doc.parent(id), index: index + 1, block: tail },
    ];
    store.apply(&tx(ops), None).unwrap();
    new
}

fn send(from: &Store, to: &mut Store) {
    to.import(&from.export_since(&to.version()).unwrap()).unwrap();
}

#[test]
fn an_anchor_follows_its_text_into_the_split_off_block() {
    let (mut one, mut two, a) = pair("alpha beta");
    let end = one.anchor(Position::new(a, 10)).unwrap();
    let inside = one.anchor(Position::new(a, 8)).unwrap();
    let before = one.anchor(Position::new(a, 2)).unwrap();
    let new = split(&mut two, a, 5);
    send(&two, &mut one);
    assert_eq!(one.resolve(&end), Some(Position::new(new, 5)));
    assert_eq!(one.resolve(&inside), Some(Position::new(new, 3)));
    assert_eq!(one.resolve(&before), Some(Position::new(a, 2)));
}

#[test]
fn an_anchor_at_the_split_point_stays_at_the_end_of_its_block() {
    let (mut one, mut two, a) = pair("alpha beta");
    let at = one.anchor(Position::new(a, 5)).unwrap();
    split(&mut two, a, 5);
    send(&two, &mut one);
    assert_eq!(one.resolve(&at), Some(Position::new(a, 5)));
}

#[test]
fn an_anchor_follows_through_two_splits() {
    let (mut one, mut two, a) = pair("one two three");
    let end = one.anchor(Position::new(a, 13)).unwrap();
    let mid = one.anchor(Position::new(a, 5)).unwrap();
    let b = split(&mut two, a, 7);
    let c = split(&mut two, b, 0);
    let d = split(&mut two, a, 3);
    send(&two, &mut one);
    assert_eq!(one.snapshot().flat(), vec![a, d, b, c]);
    assert_eq!(one.resolve(&mid), Some(Position::new(d, 2)));
    assert_eq!(one.resolve(&end), Some(Position::new(c, 6)));
}

#[test]
fn text_put_in_before_the_split_does_not_stop_the_anchor() {
    let (mut one, mut two, a) = pair("alpha beta");
    let end = one.anchor(Position::new(a, 10)).unwrap();
    two.apply(&tx(vec![replace(a, 0..0, "a long new start, then ")]), None).unwrap();
    let new = split(&mut two, a, "a long new start, then alpha".len());
    send(&two, &mut one);
    assert_eq!(one.resolve(&end), Some(Position::new(new, 5)));
}

#[test]
fn a_new_block_with_the_same_text_does_not_take_the_anchor() {
    let (mut one, mut two, a) = pair("hello world");
    let end = one.anchor(Position::new(a, 11)).unwrap();
    let new = two.ids().next_id();
    let draft = BlockDraft::new(new, kinds::PARAGRAPH).text(InlineText::plain("world"));
    two.apply(&tx(vec![Op::InsertBlock { parent: None, index: 1, block: draft }]), None).unwrap();
    send(&two, &mut one);
    assert_eq!(one.resolve(&end), Some(Position::new(a, 11)));
}

#[test]
fn an_edit_in_the_moved_text_leaves_the_anchor_in_its_block() {
    let (mut one, mut two, a) = pair("alpha beta");
    let end = one.anchor(Position::new(a, 10)).unwrap();
    one.apply(&tx(vec![replace(a, 10..10, "!")]), None).unwrap();
    split(&mut two, a, 5);
    send(&two, &mut one);
    // Both edits merged: the tail no longer matches, so the anchor is
    // where its cursor is, never off the block.
    let at = one.resolve(&end).unwrap();
    let text = one.snapshot().get(at.block).unwrap().content.text().to_owned();
    assert!(at.offset <= text.len());
}

/// Blocks `A "x world"`, `B "foo"`, `C "world"`: the other replica
/// deletes `B` and the tail of `A`. `C` was there before and only
/// matches the lost tail by chance, so the anchor stays in `A`.
#[test]
fn an_anchor_does_not_move_into_a_block_that_was_there_before() {
    let (mut one, mut two, a) = pair("x world");
    let b = one.ids().next_id();
    let c = one.ids().next_id();
    let draft =
        |id, text: &str| BlockDraft::new(id, kinds::PARAGRAPH).text(InlineText::plain(text));
    one.apply(
        &tx(vec![
            Op::InsertBlock { parent: None, index: 1, block: draft(b, "foo") },
            Op::InsertBlock { parent: None, index: 2, block: draft(c, "world") },
        ]),
        None,
    )
    .unwrap();
    send(&one, &mut two);
    let end = one.anchor(Position::new(a, 7)).unwrap();
    two.apply(&tx(vec![Op::RemoveBlock { id: b }, replace(a, 1..7, "")]), None).unwrap();
    send(&two, &mut one);
    assert_eq!(one.resolve(&end), Some(Position::new(a, 1)));
}
