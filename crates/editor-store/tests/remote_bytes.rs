// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bytes from outside: damaged, out of order, stale or past a
//! limit. Each is refused or degraded; none panics.

mod common;

use common::*;
use editor_model::*;
use editor_store::Store;

/// A small document with nesting, marks, a property and some history.
fn sample() -> (Store, BlockId, BlockId) {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, None, 0, "alpha");
    let b = add(&mut store, Some(a), 0, "béta");
    store
        .apply(
            &tx(vec![
                Op::AddMark { id: a, range: 1..4, mark: Mark::Bold },
                Op::SetProp { id: b, key: "level".into(), value: Some(PropValue::Int(2)) },
            ]),
            None,
        )
        .unwrap();
    (store, a, b)
}

/// Every prefix of `bytes` and every single flipped byte.
fn damaged(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = (0..bytes.len()).map(|len| bytes[..len].to_vec()).collect();
    for at in 0..bytes.len() {
        for flip in [0x01, 0x80, 0xff] {
            let mut copy = bytes.to_vec();
            copy[at] ^= flip;
            out.push(copy);
        }
    }
    out
}

#[test]
fn damaged_snapshots_are_refused_or_read_as_a_valid_document() {
    let (store, ..) = sample();
    let bytes = store.export_snapshot().unwrap();
    let whole = store.snapshot();
    for bad in damaged(&bytes) {
        if let Ok(opened) = Store::open(registry(), 2, &bad) {
            // Whatever was read is a document the model accepts.
            let doc = opened.snapshot();
            assert!(doc.len() <= whole.len());
            assert!(opened.export_snapshot().is_ok());
        }
    }
    assert!(Store::open(registry(), 2, &[]).is_err());
}

#[test]
fn damaged_updates_leave_the_receiver_as_it_was() {
    let (mut one, a, _) = sample();
    let mut two = Store::open(registry(), 2, &one.export_snapshot().unwrap()).unwrap();
    let before = two.snapshot();
    one.apply(&tx(vec![replace(a, 5..5, " more")]), None).unwrap();
    add(&mut one, None, 1, "new");
    let update = one.export_since(&two.version()).unwrap();
    for len in 0..update.len() {
        let version = two.version();
        match two.import(&update[..len]) {
            Err(_) => {
                assert_eq!(two.version(), version, "prefix of {len} bytes");
                assert_same(&two.snapshot(), &before);
            }
            Ok(changes) => assert!(changes.is_empty(), "prefix of {len} bytes"),
        }
    }
    assert!(two.import(&[]).is_err());
    assert!(two.import(&[0u8; 64]).is_err());
    assert!(two.import(&[0xff; 4096]).is_err());
    // The receiver still takes the real update and can still edit.
    let changes = two.import(&update).unwrap();
    assert_eq!(changes.added.len(), 1);
    assert_eq!(text(&two, a), "alpha more");
    two.apply(&tx(vec![replace(a, 0..0, "> ")]), None).unwrap();
    assert_matches_bytes(&two);
    one.import(&two.export_since(&one.version()).unwrap()).unwrap();
    assert_same(&one.snapshot(), &two.snapshot());
}

#[test]
fn flipped_bytes_in_an_update_never_corrupt_the_snapshot() {
    let (mut one, a, _) = sample();
    let base = one.export_snapshot().unwrap();
    let from = one.version();
    one.apply(&tx(vec![replace(a, 0..0, "x")]), None).unwrap();
    let update = one.export_since(&from).unwrap();
    let mut two = Store::open(registry(), 2, &base).unwrap();
    for bad in damaged(&update) {
        // Accepted or refused, the snapshot is what the bytes hold.
        let _ = two.import(&bad);
    }
    assert_matches_bytes(&two);
    two.import(&update).unwrap();
    assert_same(&one.snapshot(), &two.snapshot());
}

#[test]
fn a_bad_version_marker_is_an_error() {
    let (store, ..) = sample();
    let version = store.version();
    for len in 1..version.len() {
        // A cut marker is refused or read as some older version.
        let _ = store.export_since(&version[..len]);
    }
    assert!(store.export_since(b"\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff").is_err());
    assert!(store.export_since(&[0xff; 4096]).is_err());
}

#[test]
fn a_version_ahead_of_the_store_exports_nothing_new() {
    let (mut one, a, _) = sample();
    let two = Store::open(registry(), 2, &one.export_snapshot().unwrap()).unwrap();
    one.apply(&tx(vec![replace(a, 0..0, "later ")]), None).unwrap();
    add(&mut one, None, 1, "later block");
    // `two` is asked for what `one` lacks, though `one` is ahead.
    let nothing = two.export_since(&one.version()).unwrap();
    let before = one.snapshot();
    assert!(one.import(&nothing).unwrap().is_empty());
    assert_same(&one.snapshot(), &before);
    // A version from a document that shares no history.
    let mut other = Store::new(registry(), 7);
    add(&mut other, None, 0, "elsewhere");
    let all = two.export_since(&other.version()).unwrap();
    let opened = Store::open(registry(), 3, &all).unwrap();
    assert_same(&opened.snapshot(), &two.snapshot());
}

#[test]
fn a_stale_version_resends_what_the_receiver_has_without_harm() {
    let (mut one, a, _) = sample();
    let mut two = Store::open(registry(), 2, &one.export_snapshot().unwrap()).unwrap();
    let stale = two.version();
    one.apply(&tx(vec![replace(a, 5..5, "!")]), None).unwrap();
    two.import(&one.export_since(&stale).unwrap()).unwrap();
    one.apply(&tx(vec![replace(a, 6..6, "?")]), None).unwrap();
    // The marker is from before the first update; the overlap is ignored.
    let again = one.export_since(&stale).unwrap();
    let changes = two.import(&again).unwrap();
    assert_eq!(changes.changed, [a]);
    assert_eq!(text(&two, a), "alpha!?");
    assert!(two.import(&again).unwrap().is_empty());
    // The empty version asks for everything.
    let empty = Store::new(registry(), 9).version();
    let all = one.export_since(&empty).unwrap();
    assert!(two.import(&all).unwrap().is_empty());
    assert_same(&Store::open(registry(), 4, &all).unwrap().snapshot(), &one.snapshot());
}

#[test]
fn an_update_that_arrives_before_the_one_it_builds_on_waits_for_it() {
    let (mut one, a, _) = sample();
    let mut two = Store::open(registry(), 2, &one.export_snapshot().unwrap()).unwrap();
    let v0 = one.version();
    one.apply(&tx(vec![replace(a, 5..5, " one")]), None).unwrap();
    let c = add(&mut one, None, 1, "c");
    let first = one.export_since(&v0).unwrap();
    let v1 = one.version();
    one.apply(&tx(vec![replace(c, 1..1, "!"), replace(a, 9..9, " two")]), None).unwrap();
    let second = one.export_since(&v1).unwrap();

    let before = two.snapshot();
    assert!(two.import(&second).unwrap().is_empty());
    assert_same(&two.snapshot(), &before);
    let changes = two.import(&first).unwrap();
    assert_eq!(changes.added, [c]);
    assert_same(&two.snapshot(), &one.snapshot());
    assert_matches_bytes(&two);
}

#[test]
fn the_same_bytes_twice_and_a_snapshot_over_live_state_change_nothing() {
    let (mut one, a, b) = sample();
    let snapshot = one.export_snapshot().unwrap();
    assert!(one.import(&snapshot).unwrap().is_empty());
    let mut two = Store::open(registry(), 2, &snapshot).unwrap();
    two.apply(&tx(vec![Op::RemoveBlock { id: b }]), None).unwrap();
    // An older snapshot does not bring the removed block back.
    assert!(two.import(&snapshot).unwrap().is_empty());
    assert!(!two.snapshot().contains(b));
    let changes = one.import(&two.export_snapshot().unwrap()).unwrap();
    assert_eq!(changes.removed, [b]);
    assert_eq!(one.snapshot().flat(), [a]);
}

#[test]
fn opening_keeps_new_ids_clear_of_the_ones_in_the_bytes() {
    let (one, ..) = sample();
    let bytes = one.export_snapshot().unwrap();
    // The same replica number opens its own document again.
    let mut again = Store::open(registry(), 1, &bytes).unwrap();
    let id = again.ids().next_id();
    assert!(!again.snapshot().contains(id));
    let mut merged = Store::new(registry(), 1);
    merged.import(&bytes).unwrap();
    let id = merged.ids().next_id();
    assert!(!merged.snapshot().contains(id));
}

#[test]
fn remote_structure_past_a_limit_is_left_out() {
    let limits = Limits { blocks: 4, depth: 2, ..Limits::default() };
    let mut one = Store::new(registry(), 1);
    let a = add(&mut one, None, 0, "a");
    let b = add(&mut one, Some(a), 0, "b");
    let c = add(&mut one, None, 1, "c");
    let mut small = Store::with_limits(registry(), 2, limits.clone());
    small.import(&one.export_snapshot().unwrap()).unwrap();
    assert_eq!(small.snapshot().len(), 3);

    // A remote move that makes the tree too deep takes the subtree out.
    one.apply(&tx(vec![Op::MoveBlock { id: c, parent: Some(b), index: 0 }]), None).unwrap();
    let changes = small.import(&one.export_since(&small.version()).unwrap()).unwrap();
    assert_eq!(changes.removed, [c]);
    assert_eq!(small.snapshot().flat(), [a, b]);
    assert_matches_limits(&small, &limits);
    // Moved back within the limit, it returns.
    one.apply(&tx(vec![Op::MoveBlock { id: c, parent: None, index: 1 }]), None).unwrap();
    let changes = small.import(&one.export_since(&small.version()).unwrap()).unwrap();
    assert_eq!(changes.added, [c]);

    // Remote blocks past the count are left out, in document order.
    let d = add(&mut one, None, 2, "d");
    let e = add(&mut one, None, 3, "e");
    let changes = small.import(&one.export_since(&small.version()).unwrap()).unwrap();
    assert_eq!(changes.added, [d]);
    assert_eq!(small.snapshot().flat(), [a, b, c, d]);
    assert_matches_limits(&small, &limits);
    // A local insert at the limit is refused and changes nothing.
    let id = small.ids().next_id();
    let block = BlockDraft::new(id, kinds::PARAGRAPH);
    let version = small.version();
    assert!(
        small.apply(&tx(vec![Op::InsertBlock { parent: None, index: 0, block }]), None).is_err()
    );
    assert_eq!(small.version(), version);
    // A remote removal makes room for the block that was left out.
    one.apply(&tx(vec![Op::RemoveBlock { id: a }]), None).unwrap();
    let changes = small.import(&one.export_since(&small.version()).unwrap()).unwrap();
    assert_eq!(changes.removed, [a, b]);
    assert_eq!(changes.added, [e]);
    assert_eq!(small.snapshot().flat(), [c, d, e]);
    assert_matches_limits(&small, &limits);
}

#[test]
fn a_remote_edit_to_a_left_out_block_is_harmless() {
    let limits = Limits { blocks: 1, ..Limits::default() };
    let mut one = Store::new(registry(), 1);
    let a = add(&mut one, None, 0, "a");
    let b = add(&mut one, None, 1, "b");
    let mut small = Store::with_limits(registry(), 2, limits.clone());
    small.import(&one.export_snapshot().unwrap()).unwrap();
    assert_eq!(small.snapshot().flat(), [a]);
    one.apply(&tx(vec![replace(b, 1..1, " grows")]), None).unwrap();
    let changes = small.import(&one.export_since(&small.version()).unwrap()).unwrap();
    assert!(changes.is_empty());
    assert_eq!(small.snapshot().flat(), [a]);
    assert_matches_limits(&small, &limits);
}

#[test]
fn the_normalizer_repairs_after_an_import_outside_the_undo_history() {
    let mut one = Store::new(registry(), 1);
    let a = add(&mut one, None, 0, "only");
    let mut two = Store::open(registry(), 2, &one.export_snapshot().unwrap()).unwrap();
    two.set_normalizer(Box::new(|doc, _, ids| {
        if doc.is_empty() {
            let block = BlockDraft::new(ids.next_id(), kinds::PARAGRAPH);
            vec![Op::InsertBlock { parent: None, index: 0, block }]
        } else {
            Vec::new()
        }
    }));
    one.apply(&tx(vec![Op::RemoveBlock { id: a }]), None).unwrap();
    let changes = two.import(&one.export_since(&two.version()).unwrap()).unwrap();
    assert_eq!(changes.removed, [a]);
    assert_eq!(changes.added.len(), 1);
    assert_eq!(two.snapshot().len(), 1);
    // The repair is not the user's to undo.
    assert!(!two.can_undo());
    assert!(two.undo().is_none());
    assert_matches_bytes(&two);
    // The repair reaches the other replica like any change.
    one.import(&two.export_since(&one.version()).unwrap()).unwrap();
    assert_same(&one.snapshot(), &two.snapshot());
}

#[test]
fn opening_reserves_deleted_ids_even_without_a_change_report() {
    let mut store = Store::new(registry(), 1);
    let kept = add(&mut store, None, 0, "kept");
    let gone = add(&mut store, None, 1, "gone");
    store.apply(&tx(vec![Op::RemoveBlock { id: gone }]), None).unwrap();
    let bytes = store.export_snapshot().unwrap();
    let mut reopened = Store::open(registry(), 1, &bytes).unwrap();
    assert_eq!(reopened.snapshot().flat(), [kept]);
    let fresh = add(&mut reopened, None, 1, "new");
    assert_ne!(fresh, gone);
    assert_eq!(reopened.snapshot().flat(), [kept, fresh]);
}
