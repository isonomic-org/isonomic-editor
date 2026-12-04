// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use editor_model::*;
use editor_store::{Checkpoint, Store};

fn registry() -> Arc<Registry> {
    let mut registry = Registry::new();
    registry.register(BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any));
    Arc::new(registry)
}

fn tx(ops: Vec<Op>) -> Transaction {
    Transaction { ops, selection: None, intent: Intent::Command }
}

fn add(store: &mut Store, index: usize, text: &str) -> BlockId {
    let id = store.ids().next_id();
    let block = BlockDraft::new(id, kinds::PARAGRAPH).text(InlineText::plain(text));
    store.apply(&tx(vec![Op::InsertBlock { parent: None, index, block }]), None).unwrap();
    id
}

fn type_at_end(store: &mut Store, id: BlockId, text: &str) {
    let end = store.snapshot().get(id).unwrap().content.text().len();
    let op = Op::ReplaceText { id, range: end..end, with: InlineText::plain(text) };
    store.apply(&tx(vec![op]), None).unwrap();
}

fn text(doc: &Document, id: BlockId) -> String {
    doc.get(id).unwrap().content.text().to_owned()
}

fn assert_same(a: &Document, b: &Document) {
    assert_eq!(a.flat(), b.flat());
    for id in a.flat() {
        assert_eq!(a.get(id), b.get(id), "block {id}");
        assert_eq!(a.parent(id), b.parent(id));
    }
}

#[test]
fn a_checkout_shows_the_past_and_leaves_the_live_store_alone() {
    let mut store = Store::new(registry(), 1);
    let empty = store.checkpoint();
    let a = add(&mut store, 0, "one");
    let first = store.checkpoint();
    type_at_end(&mut store, a, " two");
    let b = add(&mut store, 1, "three");
    let version = store.version();

    let past = store.checkout(&first).unwrap();
    assert_eq!(past.flat(), vec![a]);
    assert_eq!(text(&past, a), "one");
    assert!(store.checkout(&empty).unwrap().flat().is_empty());
    assert_same(&store.checkout(&store.checkpoint()).unwrap(), &store.snapshot());

    assert_eq!(store.version(), version);
    assert_eq!(text(&store.snapshot(), a), "one two");
    assert_eq!(store.snapshot().flat(), vec![a, b]);
    assert!(store.can_undo());
    store.undo().unwrap();
    assert_eq!(store.snapshot().flat(), vec![a]);
}

#[test]
fn a_diff_between_checkpoints_names_what_changed() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, 0, "one");
    let gone = add(&mut store, 1, "gone");
    let from = store.checkpoint();
    type_at_end(&mut store, a, "!");
    store.apply(&tx(vec![Op::RemoveBlock { id: gone }]), None).unwrap();
    let b = add(&mut store, 1, "new");
    let to = store.checkpoint();

    let changes = store.diff(&from, &to).unwrap();
    assert_eq!(changes.added, vec![b]);
    assert_eq!(changes.removed, vec![gone]);
    assert_eq!(changes.changed, vec![a]);
    let back = store.diff(&to, &from).unwrap();
    assert_eq!(back.added, vec![gone]);
    assert_eq!(back.removed, vec![b]);
    assert_eq!(store.diff(&to, &to).unwrap(), Changes::default());
}

#[test]
fn a_checkpoint_survives_bytes_and_a_reopened_store() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, 0, "one");
    let saved = store.checkpoint().to_bytes();
    type_at_end(&mut store, a, " more");
    let reopened = Store::open(registry(), 2, &store.export_snapshot().unwrap()).unwrap();
    let at = Checkpoint::from_bytes(&saved).unwrap();
    assert_eq!(at, Checkpoint::from_bytes(&saved).unwrap());
    assert_eq!(text(&reopened.checkout(&at).unwrap(), a), "one");
}

#[test]
fn bad_or_unknown_checkpoints_are_errors() {
    let mut store = Store::new(registry(), 1);
    add(&mut store, 0, "one");
    for bytes in [&b""[..], b"\xff", b"\x01\x02\x03", &[0xff; 64]] {
        if let Ok(at) = Checkpoint::from_bytes(bytes) {
            let _ = store.checkout(&at);
        }
    }
    let mut other = Store::new(registry(), 7);
    add(&mut other, 0, "elsewhere");
    let foreign = other.checkpoint();
    assert!(store.checkout(&foreign).is_err());
    assert!(store.diff(&store.checkpoint(), &foreign).is_err());
    assert!(store.export_compacted(&foreign).is_err());
}

#[test]
fn compaction_keeps_the_document_and_drops_old_history() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, 0, "");
    let early = store.checkpoint();
    for round in 0..300 {
        type_at_end(&mut store, a, "x");
        if round % 3 == 0 {
            let end = store.snapshot().get(a).unwrap().content.text().len();
            let op = Op::ReplaceText { id: a, range: end - 1..end, with: InlineText::default() };
            store.apply(&tx(vec![op]), None).unwrap();
        }
    }
    let before = store.snapshot();
    let full = store.export_snapshot().unwrap();
    let compacted = store.export_compacted(&store.checkpoint()).unwrap();
    assert!(compacted.len() < full.len(), "{} >= {}", compacted.len(), full.len());
    assert_same(&Store::open(registry(), 2, &compacted).unwrap().snapshot(), &before);

    store.compact().unwrap();
    let cut = store.checkpoint();
    assert_same(&store.snapshot(), &before);
    assert!(!store.can_undo() && !store.can_redo());
    assert!(store.export_snapshot().unwrap().len() < full.len());
    assert!(store.checkout(&early).is_err());
    assert_same(&store.checkout(&store.checkpoint()).unwrap(), &before);

    // The compacted store keeps editing, undoing and syncing.
    let b = add(&mut store, 1, "after");
    assert!(store.undo().is_some());
    assert!(!store.snapshot().contains(b));
    type_at_end(&mut store, a, "y");
    assert_same(&store.checkout(&cut).unwrap(), &before);
    assert_eq!(store.diff(&cut, &store.checkpoint()).unwrap().changed, vec![a]);
    let reopened = Store::open(registry(), 3, &store.export_snapshot().unwrap()).unwrap();
    assert_same(&reopened.snapshot(), &store.snapshot());
}

#[test]
fn compacting_an_empty_store_is_harmless() {
    let mut store = Store::new(registry(), 1);
    store.compact().unwrap();
    assert!(store.snapshot().flat().is_empty());
    let a = add(&mut store, 0, "first");
    assert_eq!(text(&store.snapshot(), a), "first");
}
