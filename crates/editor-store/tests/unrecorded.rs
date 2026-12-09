// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Changes applied as no undo step, before and after recorded ones.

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

fn text(store: &Store, id: BlockId) -> String {
    store.snapshot().get(id).unwrap().content.text().to_owned()
}

#[test]
fn an_unrecorded_change_after_recorded_steps_is_skipped_by_undo() {
    let mut store = Store::new(registry(), 1);
    let a = store.ids().next_id();
    let block = BlockDraft::new(a, kinds::PARAGRAPH).text(InlineText::plain("one"));
    store.apply_unrecorded(&tx(vec![Op::InsertBlock { parent: None, index: 0, block }])).unwrap();
    assert!(!store.can_undo());
    store.apply(&tx(vec![replace(a, 3..3, " two")]), None).unwrap();
    store.apply(&tx(vec![replace(a, 7..7, " three")]), None).unwrap();
    let b = store.ids().next_id();
    let block = BlockDraft::new(b, kinds::PARAGRAPH).text(InlineText::plain("outside"));
    store.apply_unrecorded(&tx(vec![Op::InsertBlock { parent: None, index: 1, block }])).unwrap();
    assert_eq!(text(&store, a), "one two three");

    store.undo().unwrap();
    assert_eq!(text(&store, a), "one two", "undo takes back the user's last step");
    assert_eq!(text(&store, b), "outside");
    store.undo().unwrap();
    assert_eq!(text(&store, a), "one");
    assert!(!store.can_undo());
    assert_eq!(store.snapshot().flat(), vec![a, b]);

    store.redo().unwrap();
    store.redo().unwrap();
    assert_eq!(text(&store, a), "one two three");
    assert_eq!(text(&store, b), "outside");
}

#[test]
fn a_recorded_step_after_an_unrecorded_one_is_its_own_step() {
    let mut store = Store::new(registry(), 1);
    let a = store.ids().next_id();
    let block = BlockDraft::new(a, kinds::PARAGRAPH).text(InlineText::plain("x"));
    store.apply(&tx(vec![Op::InsertBlock { parent: None, index: 0, block }]), None).unwrap();
    store.apply_unrecorded(&tx(vec![replace(a, 1..1, "y")])).unwrap();
    store.apply(&tx(vec![replace(a, 2..2, "z")]), None).unwrap();
    store.undo().unwrap();
    assert_eq!(text(&store, a), "xy");
    store.undo().unwrap();
    assert!(store.snapshot().is_empty());
    assert!(!store.can_undo());
}

#[test]
fn an_unrecorded_change_after_an_undo_clears_the_redo() {
    let mut store = Store::new(registry(), 1);
    let a = store.ids().next_id();
    let block = BlockDraft::new(a, kinds::PARAGRAPH).text(InlineText::plain("one"));
    store.apply_unrecorded(&tx(vec![Op::InsertBlock { parent: None, index: 0, block }])).unwrap();
    store.apply(&tx(vec![replace(a, 3..3, " two")]), None).unwrap();
    store.apply(&tx(vec![replace(a, 7..7, " three")]), None).unwrap();
    store.undo().unwrap();
    assert!(store.can_redo());

    store.apply_unrecorded(&tx(vec![replace(a, 0..0, ">")])).unwrap();
    assert!(!store.can_redo(), "the redo history is cleared");
    assert!(store.redo().is_none());
    assert_eq!(text(&store, a), ">one two");

    // Undo still takes back the user's step before it, and keeps the
    // unrecorded change.
    store.undo().unwrap();
    assert_eq!(text(&store, a), ">one");
    assert!(!store.can_undo());
    store.redo().unwrap();
    assert_eq!(text(&store, a), ">one two");
}
