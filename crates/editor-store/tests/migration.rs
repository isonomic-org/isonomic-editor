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

const NOTE: &str = "note";

/// Version 2 of a note calls `tone` `hue`.
fn note_v2(from: u32, mut props: Props) -> Props {
    if from < 2
        && let Some(tone) = props.remove("tone")
    {
        props.insert("hue".into(), tone);
    }
    props
}

/// Callouts and notes at version 2, paragraphs at version 1.
fn two_types() -> Arc<Registry> {
    let mut registry = Registry::new();
    registry.register(BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any));
    let callout = BlockSchema::new(CALLOUT, ContentKind::Inline, ChildPolicy::None);
    registry.register(callout.migrated(2, to_v2));
    let note = BlockSchema::new(NOTE, ContentKind::Inline, ChildPolicy::None);
    registry.register(note.migrated(2, note_v2));
    Arc::new(registry)
}

/// A callout written at version 2, with its size set.
fn new_callout(store: &mut Store) -> BlockId {
    let id = store.ids().next_id();
    let block = BlockDraft::new(id, CALLOUT)
        .prop("tone", PropValue::Text("red".into()))
        .prop("size", PropValue::Int(5));
    store.apply(&tx(vec![Op::InsertBlock { parent: None, index: 0, block }]), None).unwrap();
    id
}

fn set_kind(store: &mut Store, id: BlockId, kind: &str) {
    store.apply(&tx(vec![Op::SetKind { id, kind: BlockKind::new(kind) }]), None).unwrap();
}

fn reopened(store: &Store, registry: Arc<Registry>, id: BlockId) -> Props {
    let reopened = Store::open(registry, 9, &store.export_snapshot().unwrap()).unwrap();
    reopened.snapshot().get(id).unwrap().props.clone()
}

#[test]
fn a_new_type_reads_props_from_another_type_as_its_first_version() {
    let mut store = Store::new(two_types(), 1);
    let id = new_callout(&mut store);
    // Both types are at version 2, but the callout's version 2 says
    // nothing about a note's: the note's migration runs.
    set_kind(&mut store, id, NOTE);
    let want = props(&[("hue", PropValue::Text("red".into())), ("size", PropValue::Int(5))]);
    assert_eq!(store.snapshot().get(id).unwrap().props, want);
    assert_eq!(reopened(&store, two_types(), id), want);
    // An edit as a note writes them at the note's version 2.
    let op = Op::SetProp { id, key: "size".into(), value: Some(PropValue::Int(6)) };
    store.apply(&tx(vec![op]), None).unwrap();
    let want = props(&[("hue", PropValue::Text("red".into())), ("size", PropValue::Int(6))]);
    assert_eq!(store.snapshot().get(id).unwrap().props, want);
    assert_eq!(reopened(&store, two_types(), id), want);
}

#[test]
fn a_type_with_a_lower_version_still_migrates_props_it_is_given() {
    // Callouts at version 3, notes at version 2: the callout's props
    // are at a later version than the note has, and the note still
    // reads them as its version 1.
    let mut registry = Registry::new();
    let callout = BlockSchema::new(CALLOUT, ContentKind::Inline, ChildPolicy::None);
    registry.register(callout.migrated(3, to_v3));
    let note = BlockSchema::new(NOTE, ContentKind::Inline, ChildPolicy::None);
    registry.register(note.migrated(2, note_v2));
    let registry = Arc::new(registry);
    let mut store = Store::new(registry.clone(), 1);
    let id = new_callout(&mut store);
    set_kind(&mut store, id, NOTE);
    let want = props(&[("hue", PropValue::Text("red".into())), ("size", PropValue::Int(5))]);
    assert_eq!(store.snapshot().get(id).unwrap().props, want);
    assert_eq!(reopened(&store, registry, id), want);
}

#[test]
fn changing_type_and_back_keeps_the_props_as_they_were() {
    let mut store = Store::new(two_types(), 1);
    let id = new_callout(&mut store);
    let want = props(&[("size", PropValue::Int(5)), ("tone", PropValue::Text("red".into()))]);
    set_kind(&mut store, id, kinds::PARAGRAPH);
    assert_eq!(store.snapshot().get(id).unwrap().props, want);
    set_kind(&mut store, id, CALLOUT);
    // Still the callout's version 2: not migrated again, size kept.
    assert_eq!(store.snapshot().get(id).unwrap().props, want);
    assert_eq!(reopened(&store, two_types(), id), want);
    store.undo().unwrap();
    assert_eq!(store.snapshot().get(id).unwrap().props, want);
}

/// Version 3 calls `tone` `shade`.
fn to_v3(from: u32, props: Props) -> Props {
    let mut props = to_v2(from, props);
    if from < 3
        && let Some(tone) = props.remove("tone")
    {
        props.insert("shade".into(), tone);
    }
    props
}

fn registry_v3() -> Arc<Registry> {
    let mut registry = Registry::new();
    let callout = BlockSchema::new(CALLOUT, ContentKind::Inline, ChildPolicy::None);
    registry.register(callout.migrated(3, to_v3));
    Arc::new(registry)
}

#[test]
fn inserting_writes_the_props_at_the_types_version() {
    let mut store = Store::new(registry(2), 1);
    let id = new_callout(&mut store);
    let at_v2 = props(&[("size", PropValue::Int(5)), ("tone", PropValue::Text("red".into()))]);
    assert_eq!(reopened(&store, registry(2), id), at_v2);
    // A later schema migrates them from version 2, not from 1: size
    // is kept, and only the rename to version 3 runs.
    let at_v3 = props(&[("shade", PropValue::Text("red".into())), ("size", PropValue::Int(5))]);
    assert_eq!(reopened(&store, registry_v3(), id), at_v3);
    // Inserted by a replica on version 1, the same props are migrated.
    let mut old = Store::new(registry(1), 2);
    let id = old.ids().next_id();
    let block = BlockDraft::new(id, CALLOUT).prop("color", PropValue::Text("blue".into()));
    old.apply(&tx(vec![Op::InsertBlock { parent: None, index: 0, block }]), None).unwrap();
    assert_eq!(reopened(&old, registry(2), id), migrated());
}

#[test]
fn a_stale_prop_merged_next_to_newer_ones_is_migrated() {
    // With more earlier edits the old replica's write wins over the
    // new replica's delete of `color`; with none it loses. Both read
    // the same.
    for earlier in [0, 8] {
        let (bytes, id) = old_document();
        let mut new = Store::open(registry(2), 2, &bytes).unwrap();
        let mut old = Store::open(registry(1), 3, &bytes).unwrap();
        // The new replica writes the props at version 2 while the old
        // one sets `color` at version 1.
        let op = Op::SetProp { id, key: "size".into(), value: Some(PropValue::Int(5)) };
        new.apply(&tx(vec![op]), None).unwrap();
        for value in (0..earlier).map(|n| n.to_string()).chain(["green".to_owned()]) {
            let op = Op::SetProp { id, key: "color".into(), value: Some(PropValue::Text(value)) };
            old.apply(&tx(vec![op]), None).unwrap();
        }
        let (new_version, old_version) = (new.version(), old.version());
        new.import(&old.export_since(&new_version).unwrap()).unwrap();
        old.import(&new.export_since(&old_version).unwrap()).unwrap();

        let want = props(&[("size", PropValue::Int(5)), ("tone", PropValue::Text("blue".into()))]);
        assert_eq!(new.snapshot().get(id).unwrap().props, want, "{earlier}");
        assert_eq!(reopened(&new, registry(2), id), want, "{earlier}");
        assert_eq!(reopened(&old, registry(2), id), want, "{earlier}");
    }
}

#[test]
fn props_all_removed_at_a_later_version_stay_removed() {
    let mut store = Store::new(registry(2), 1);
    let id = new_callout(&mut store);
    for key in ["size", "tone"] {
        let op = Op::SetProp { id, key: key.into(), value: None };
        store.apply(&tx(vec![op]), None).unwrap();
    }
    assert_eq!(store.snapshot().get(id).unwrap().props, Props::new());
    assert_eq!(reopened(&store, registry(2), id), Props::new());
}
