// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Version history: checkpoints, read-only checkout, diff, restore and
//! compaction.

mod common;

use common::*;
use editor_model::*;
use editor_store::{Checkpoint, Store, diff};

#[test]
fn a_checkpoint_opens_read_only_as_it_was() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, None, 0, "first");
    let v1 = store.checkpoint();
    store.apply(&tx(vec![replace(a, 5..5, " edit")]), None).unwrap();
    let b = add(&mut store, None, 1, "later");
    let version = store.version();

    let past = store.checkout(&v1).unwrap();
    assert_eq!(past.flat(), vec![a]);
    assert_eq!(past.get(a).unwrap().content.text(), "first");
    assert!(past.get(b).is_none());
    assert_eq!(store.version(), version, "checking out changes nothing");
    assert_eq!(text(&store, a), "first edit");

    let bytes = v1.as_bytes().to_vec();
    assert_eq!(Checkpoint::from_bytes(&bytes), Some(v1));
    assert!(Checkpoint::from_bytes(&[0xff, 0xff, 0xff]).is_none());
}

#[test]
fn diff_lists_what_changed_between_versions() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, None, 0, "keep this");
    let b = add(&mut store, None, 1, "goes away");
    let c = add(&mut store, None, 2, "moves");
    let v1 = store.checkpoint();
    store.apply(&tx(vec![replace(a, 5..9, "that é")]), None).unwrap();
    store.apply(&tx(vec![Op::RemoveBlock { id: b }]), None).unwrap();
    store.apply(&tx(vec![Op::MoveBlock { id: c, parent: None, index: 0 }]), None).unwrap();
    let d = add(&mut store, None, 2, "new");

    let changes = diff(&store.checkout(&v1).unwrap(), &store.snapshot());
    assert_eq!(changes.added, vec![d]);
    assert_eq!(changes.removed, vec![b]);
    assert!(changes.moved.contains(&c));
    assert_eq!(changes.changed, vec![a]);
    assert_eq!(changes.text, vec![(a, 7..12)], "\"th\" is kept at the start");
    assert!(diff(&store.snapshot(), &store.snapshot()).is_empty());
}

#[test]
fn restore_brings_a_version_back_as_one_undo_step_that_syncs() {
    let mut store = Store::new(registry(), 1);
    let mut other = Store::new(registry(), 2);
    let a = add(&mut store, None, 0, "original");
    let v1 = store.checkpoint();
    store.apply(&tx(vec![replace(a, 0..8, "rewritten")]), None).unwrap();
    let b = add(&mut store, None, 1, "added later");
    store.apply(&tx(vec![Op::RemoveBlock { id: a }]), None).unwrap();
    sync(&mut store, &mut other);
    let now = store.snapshot();

    store.restore(&v1).unwrap();
    assert_eq!(store.snapshot().flat(), vec![a], "the removed block is back with its ID");
    assert_eq!(text(&store, a), "original");
    assert!(store.snapshot().get(b).is_none());
    assert_matches_bytes(&store);
    sync(&mut store, &mut other);
    assert_same(&store.snapshot(), &other.snapshot());

    store.undo().unwrap();
    assert_same(&store.snapshot(), &now);
    store.redo().unwrap();
    assert_eq!(text(&store, a), "original");
    // New blocks get IDs never used before.
    let fresh = add(&mut store, None, 1, "after restore");
    assert!(fresh != a && fresh != b);
}

#[test]
fn compaction_keeps_the_document_and_bounds_its_size() {
    let mut store = Store::new(registry(), 1);
    let mut other = Store::new(registry(), 2);
    let a = add(&mut store, None, 0, "");
    for i in 0..500 {
        let words = format!("draft {i} of a sentence that is written and taken out again ");
        store.apply(&tx(vec![replace(a, 0..0, &words)]), None).unwrap();
        store.apply(&tx(vec![replace(a, 0..words.len(), "")]), None).unwrap();
    }
    let gone = add(&mut store, None, 1, "deleted before the cut");
    store.apply(&tx(vec![Op::RemoveBlock { id: gone }]), None).unwrap();
    store.apply(&tx(vec![replace(a, 0..0, "kept")]), None).unwrap();
    sync(&mut store, &mut other);
    let before = store.export_snapshot().unwrap().len();
    let doc = store.snapshot();
    let cut = store.checkpoint();

    // A replica that has not seen the cut stops it.
    let behind = Store::new(registry(), 3).version();
    assert!(store.compact(&cut, &[other.version(), behind]).is_err());
    assert_eq!(store.export_snapshot().unwrap().len(), before);

    store.compact(&cut, &[other.version()]).unwrap();
    let after = store.export_snapshot().unwrap().len();
    assert!(after * 4 < before, "{after} bytes after, {before} before");
    assert_same(&store.snapshot(), &doc);
    assert!(!store.can_undo());
    assert_ne!(add(&mut store, None, 1, "new"), gone, "IDs are not reused");

    // It still merges edits from a replica that was past the cut.
    other.apply(&tx(vec![replace(a, 4..4, "!")]), None).unwrap();
    let update = other.export_since(&store.version()).unwrap();
    store.import(&update).unwrap();
    assert_eq!(text(&store, a), "kept!");
    let _ = store.checkout(&cut); // At the cut: may be refused, never panics.
    let later = store.checkpoint();
    assert_eq!(store.checkout(&later).unwrap().get(a).unwrap().content.text(), "kept!");
}

#[test]
fn a_version_from_elsewhere_is_refused() {
    let mut store = Store::new(registry(), 1);
    add(&mut store, None, 0, "x");
    let mut stranger = Store::new(registry(), 9);
    add(&mut stranger, None, 0, "y");
    let theirs = stranger.checkpoint();
    assert!(store.checkout(&theirs).is_err());
    assert!(store.compact(&theirs, &[]).is_err());
    let version = store.version();
    assert!(store.restore(&theirs).is_err() || store.version() == version);
}
