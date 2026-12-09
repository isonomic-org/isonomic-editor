// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The change summary names, for each block whose text changed, the
//! span of its new text that covers the change: for transactions,
//! undo, redo and merges from another replica.

mod common;

use common::*;
use editor_model::*;
use editor_store::Store;

#[test]
fn a_transaction_names_the_span_it_changed() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, None, 0, "hello world");
    let b = add(&mut store, None, 1, "untouched");
    let changes = store.apply(&tx(vec![replace(a, 6..11, "there")]), None).unwrap();
    assert_eq!(changes.text, [(a, 6..11)]);
    // Two edits in one block give one span over both.
    let ops = vec![replace(a, 0..1, "H"), replace(a, 10..11, "E")];
    let changes = store.apply(&tx(ops), None).unwrap();
    assert_eq!(changes.text, [(a, 0..11)]);
    // Text taken out leaves an empty span where it was.
    let changes = store.apply(&tx(vec![replace(a, 5..11, "")]), None).unwrap();
    assert_eq!(changes.text, [(a, 5..5)]);
    assert_eq!(text(&store, a), "Hello");
    // A mark changes no text, and the block is still listed as changed.
    let bold = Op::AddMark { id: b, range: 0..2, mark: Mark::Bold };
    let changes = store.apply(&tx(vec![bold]), None).unwrap();
    assert_eq!(changes.changed, [b]);
    assert!(changes.text.is_empty());
}

#[test]
fn added_blocks_have_no_span() {
    let mut store = Store::new(registry(), 1);
    let id = store.ids().next_id();
    let insert = Op::InsertBlock { parent: None, index: 0, block: para(id, "new") };
    let changes = store.apply(&tx(vec![insert]), None).unwrap();
    assert_eq!(changes.added, [id]);
    assert!(changes.text.is_empty());
}

#[test]
fn undo_and_redo_name_the_span_they_change() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, None, 0, "one two");
    store.apply(&tx(vec![replace(a, 3..3, " and a half")]), None).unwrap();
    let undone = store.undo().unwrap();
    assert_eq!(text(&store, a), "one two");
    // The texts share "one " and "two": the span is the shortest one
    // between them.
    assert_eq!(undone.changes.text, [(a, 4..4)]);
    let redone = store.redo().unwrap();
    assert_eq!(redone.changes.text, [(a, 4..15)]);
}

#[test]
fn a_merge_names_the_span_another_replica_changed() {
    let mut one = Store::new(registry(), 1);
    let a = add(&mut one, None, 0, "caf\u{e9} au lait");
    let mut two = Store::new(registry(), 2);
    two.import(&one.export_snapshot().unwrap()).unwrap();
    one.apply(&tx(vec![replace(a, 3..5, "e\u{301}")]), None).unwrap();
    let changes = two.import(&one.export_since(&two.version()).unwrap()).unwrap();
    assert_eq!(text(&two, a), "cafe\u{301} au lait");
    // The edit kept the "e"'s neighbours; the span covers the new
    // grapheme whole.
    assert_eq!(changes.text, [(a, 3..6)]);
}
