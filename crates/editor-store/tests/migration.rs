// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use editor_model::*;
use editor_store::Store;

const CALLOUT: &str = "callout";

/// Version 1 kept `color`; version 2 calls it `tone` and adds `size`.
fn to_v2(from: u32, mut props: Props) -> Props {
    if from < 2 {
        if let Some(color) = props.remove("color") {
            props.insert("tone".into(), color);
        }
        props.insert("size".into(), PropValue::Int(2));
    }
    props
}

fn registry(version: u32) -> Arc<Registry> {
    let mut registry = Registry::new();
    registry.register(BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any));
    let callout = BlockSchema::new(CALLOUT, ContentKind::Inline, ChildPolicy::None);
    registry.register(if version >= 2 { callout.migrated(version, to_v2) } else { callout });
    Arc::new(registry)
}

/// Version 2 with no migration registered.
fn unmigrated() -> Arc<Registry> {
    let mut registry = Registry::new();
    let mut callout = BlockSchema::new(CALLOUT, ContentKind::Inline, ChildPolicy::None);
    callout.version = 2;
    registry.register(callout);
    Arc::new(registry)
}

fn tx(ops: Vec<Op>) -> Transaction {
    Transaction { ops, selection: None, intent: Intent::Command }
}

fn props(pairs: &[(&str, PropValue)]) -> Props {
    pairs.iter().map(|(key, value)| ((*key).to_owned(), value.clone())).collect()
}

/// A document with one callout written at version 1.
fn old_document() -> (Vec<u8>, BlockId) {
    let mut store = Store::new(registry(1), 1);
    let id = store.ids().next_id();
    let block = BlockDraft::new(id, CALLOUT)
        .prop("color", PropValue::Text("blue".into()))
        .text(InlineText::plain("note"));
    store.apply(&tx(vec![Op::InsertBlock { parent: None, index: 0, block }]), None).unwrap();
    (store.export_snapshot().unwrap(), id)
}

fn migrated() -> Props {
    props(&[("size", PropValue::Int(2)), ("tone", PropValue::Text("blue".into()))])
}

#[test]
fn old_props_are_migrated_on_read_and_never_written_back() {
    let (bytes, id) = old_document();
    let store = Store::open(registry(2), 2, &bytes).unwrap();
    assert_eq!(store.snapshot().get(id).unwrap().props, migrated());
    let version = store.version();
    let other = Store::open(registry(2), 3, &bytes).unwrap();
    assert_eq!(
        store.export_since(&other.version()).unwrap(),
        other.export_since(&version).unwrap()
    );
    // Reading made no edits: both replicas are where the bytes were.
    let original = Store::open(registry(1), 4, &bytes).unwrap();
    assert_eq!(version, original.version());
    assert_eq!(other.version(), original.version());
    assert_eq!(
        original.snapshot().get(id).unwrap().props.get("color").and_then(PropValue::as_text),
        Some("blue")
    );
}

#[test]
fn props_stay_migrated_through_text_edits_undo_and_import() {
    let (bytes, id) = old_document();
    let mut store = Store::open(registry(2), 2, &bytes).unwrap();
    let op = Op::ReplaceText { id, range: 4..4, with: InlineText::plain("!") };
    store.apply(&tx(vec![op]), None).unwrap();
    assert_eq!(store.snapshot().get(id).unwrap().props, migrated());
    store.undo().unwrap();
    assert_eq!(store.snapshot().get(id).unwrap().props, migrated());

    let mut old = Store::open(registry(1), 3, &bytes).unwrap();
    let op = Op::ReplaceText { id, range: 0..0, with: InlineText::plain("> ") };
    old.apply(&tx(vec![op]), None).unwrap();
    store.import(&old.export_since(&store.version()).unwrap()).unwrap();
    let block = store.snapshot().get(id).unwrap().clone();
    assert_eq!(block.content.text(), "> note");
    assert_eq!(block.props, migrated());
}

#[test]
fn setting_a_prop_writes_the_migrated_props_at_the_new_version() {
    let (bytes, id) = old_document();
    let mut store = Store::open(registry(2), 2, &bytes).unwrap();
    let op = Op::SetProp { id, key: "size".into(), value: Some(PropValue::Int(5)) };
    store.apply(&tx(vec![op]), None).unwrap();
    let want = props(&[("size", PropValue::Int(5)), ("tone", PropValue::Text("blue".into()))]);
    assert_eq!(store.snapshot().get(id).unwrap().props, want);
    // Stored at version 2 now, so a reader does not migrate it again.
    let reopened = Store::open(registry(2), 3, &store.export_snapshot().unwrap()).unwrap();
    assert_eq!(reopened.snapshot().get(id).unwrap().props, want);
    // Undo puts back the version 1 props, which read migrated again.
    store.undo().unwrap();
    assert_eq!(store.snapshot().get(id).unwrap().props, migrated());
}

#[test]
fn blocks_inserted_at_the_current_version_are_not_migrated() {
    let mut store = Store::new(registry(2), 1);
    let id = store.ids().next_id();
    let block = BlockDraft::new(id, CALLOUT).prop("color", PropValue::Text("kept".into()));
    store.apply(&tx(vec![Op::InsertBlock { parent: None, index: 0, block }]), None).unwrap();
    let reopened = Store::open(registry(2), 3, &store.export_snapshot().unwrap()).unwrap();
    let want = props(&[("color", PropValue::Text("kept".into()))]);
    assert_eq!(reopened.snapshot().get(id).unwrap().props, want);
}

#[test]
fn a_missing_migration_leaves_props_as_they_are() {
    let (bytes, id) = old_document();
    let store = Store::open(unmigrated(), 2, &bytes).unwrap();
    let want = props(&[("color", PropValue::Text("blue".into()))]);
    assert_eq!(store.snapshot().get(id).unwrap().props, want);
}
