// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(dead_code)]

use std::sync::Arc;

use editor_model::*;
use editor_store::Store;

pub fn registry() -> Arc<Registry> {
    let mut registry = Registry::new();
    registry
        .register(BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any))
        .unwrap();
    registry
        .register(BlockSchema::new(kinds::CODE, ContentKind::Plain, ChildPolicy::None))
        .unwrap();
    registry
        .register(BlockSchema::new(kinds::DIVIDER, ContentKind::None, ChildPolicy::None))
        .unwrap();
    Arc::new(registry)
}

pub fn para(id: BlockId, text: &str) -> BlockDraft {
    BlockDraft::new(id, kinds::PARAGRAPH).text(InlineText::plain(text))
}

pub fn tx(ops: Vec<Op>) -> Transaction {
    Transaction { ops, selection: None, intent: Intent::Command }
}

pub fn add(store: &mut Store, parent: Option<BlockId>, index: usize, text: &str) -> BlockId {
    let id = store.ids().next_id();
    store.apply(&tx(vec![Op::InsertBlock { parent, index, block: para(id, text) }]), None).unwrap();
    id
}

pub fn replace(id: BlockId, range: std::ops::Range<usize>, text: &str) -> Op {
    Op::ReplaceText { id, range, with: InlineText::plain(text) }
}

/// Both documents hold the same blocks, in the same places.
pub fn assert_same(a: &Document, b: &Document) {
    assert_eq!(a.flat(), b.flat());
    for id in a.flat() {
        assert_eq!(a.get(id), b.get(id), "block {id}");
        assert_eq!(a.parent(id), b.parent(id), "parent of {id}");
    }
}

/// The snapshot must equal what a fresh replica reads from the bytes.
pub fn assert_matches_bytes(store: &Store) {
    let reopened = Store::open(registry(), 99, &store.export_snapshot().unwrap()).unwrap();
    assert_same(&store.snapshot(), &reopened.snapshot());
}

/// The snapshot must equal what a fresh replica with the same limits
/// reads from the bytes.
pub fn assert_matches_limits(store: &Store, limits: &Limits) {
    let mut fresh = Store::with_limits(registry(), 99, limits.clone());
    fresh.import(&store.export_snapshot().unwrap()).unwrap();
    assert_same(&store.snapshot(), &fresh.snapshot());
}

pub fn sync(a: &mut Store, b: &mut Store) {
    let (to_b, to_a) =
        (a.export_since(&b.version()).unwrap(), b.export_since(&a.version()).unwrap());
    b.import(&to_b).unwrap();
    a.import(&to_a).unwrap();
}

pub fn text(store: &Store, id: BlockId) -> String {
    store.snapshot().get(id).unwrap().content.text().to_owned()
}
