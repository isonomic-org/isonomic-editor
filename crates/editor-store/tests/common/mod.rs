// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Helpers shared by the tests of bytes that come from outside.

#![allow(dead_code)]

pub use std::sync::Arc;

pub use editor_model::*;
pub use editor_store::Store;

pub fn registry() -> Arc<Registry> {
    let mut registry = Registry::new();
    registry.register(BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any));
    registry.register(BlockSchema::new(kinds::CODE, ContentKind::Plain, ChildPolicy::None));
    registry.register(BlockSchema::new(kinds::DIVIDER, ContentKind::None, ChildPolicy::None));
    Arc::new(registry)
}

pub fn tx(ops: Vec<Op>) -> Transaction {
    Transaction { ops, selection: None, intent: Intent::Command }
}

pub fn add(store: &mut Store, parent: Option<BlockId>, index: usize, text: &str) -> BlockId {
    let id = store.ids().next_id();
    let block = BlockDraft::new(id, kinds::PARAGRAPH).text(InlineText::plain(text));
    store.apply(&tx(vec![Op::InsertBlock { parent, index, block }]), None).unwrap();
    id
}

pub fn replace(id: BlockId, range: std::ops::Range<usize>, text: &str) -> Op {
    Op::ReplaceText { id, range, with: InlineText::plain(text) }
}

pub fn text(store: &Store, id: BlockId) -> String {
    store.snapshot().get(id).unwrap().content.text().to_owned()
}

pub fn assert_same(a: &Document, b: &Document) {
    assert_eq!(a.flat(), b.flat());
    for id in a.flat() {
        assert_eq!(a.get(id), b.get(id), "block {id}");
        assert_eq!(a.parent(id), b.parent(id), "parent of {id}");
    }
}

/// The snapshot must equal what a fresh replica with the same limits
/// reads from the bytes.
pub fn assert_matches_bytes(store: &Store, limits: &Limits) {
    let mut fresh = Store::with_limits(registry(), 99, limits.clone());
    fresh.import(&store.export_snapshot().unwrap()).unwrap();
    assert_same(&store.snapshot(), &fresh.snapshot());
}
