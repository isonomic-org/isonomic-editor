// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Blocks a store leaves out for a limit: edits made to them elsewhere
//! cost no full read while they cannot fit, and the snapshot still
//! matches what a store with the same limits reads from the bytes.

mod common;

use common::*;
use editor_model::*;
use editor_store::Store;

/// What a store with `limits` reads from `store`'s bytes must be what
/// `store` holds.
fn assert_matches_fresh(store: &Store, limits: &Limits) {
    let mut fresh = Store::with_limits(registry(), 99, limits.clone());
    fresh.import(&store.export_snapshot().unwrap()).unwrap();
    let (a, b) = (store.snapshot(), fresh.snapshot());
    assert_eq!(a.flat(), b.flat());
    for id in a.flat() {
        assert_eq!(a.get(id), b.get(id), "block {id}");
        assert_eq!(a.parent(id), b.parent(id));
    }
}

fn pass(from: &Store, to: &mut Store) {
    to.import(&from.export_since(&to.version()).unwrap()).unwrap();
}

#[test]
fn edits_past_the_depth_limit_read_nothing_again() {
    let limits = Limits { depth: 2, ..Limits::default() };
    let mut one = Store::new(registry(), 1);
    let a = add(&mut one, None, 0, "a");
    let b = add(&mut one, Some(a), 0, "b");
    let c = add(&mut one, Some(b), 0, "c");
    let d = add(&mut one, Some(c), 0, "d");
    let mut two = Store::with_limits(registry(), 2, limits.clone());
    pass(&one, &mut two);
    assert_eq!(two.snapshot().flat(), [a, b]);
    let reads = two.full_reads();
    for id in [c, d, c] {
        one.apply(&tx(vec![replace(id, 0..0, "x")]), None).unwrap();
        let changes = two.import(&one.export_since(&two.version()).unwrap()).unwrap();
        assert_eq!(changes, Changes::default());
    }
    assert_eq!(two.full_reads(), reads);
    assert_matches_fresh(&two, &limits);
}

#[test]
fn a_left_out_block_comes_in_once_there_is_room() {
    let limits = Limits { blocks: 2, ..Limits::default() };
    let mut one = Store::new(registry(), 1);
    let a = add(&mut one, None, 0, "a");
    let b = add(&mut one, None, 1, "b");
    let c = add(&mut one, None, 2, "c");
    let mut two = Store::with_limits(registry(), 2, limits.clone());
    pass(&one, &mut two);
    assert_eq!(two.snapshot().flat(), [a, b]);
    // An edit to `c` changes nothing while the document is full.
    one.apply(&tx(vec![replace(c, 1..1, "1")]), None).unwrap();
    let reads = two.full_reads();
    pass(&one, &mut two);
    assert_eq!(two.full_reads(), reads);
    assert_matches_fresh(&two, &limits);
    // Removing a block here makes room; the next edit to `c` brings it in.
    two.apply(&tx(vec![Op::RemoveBlock { id: a }]), None).unwrap();
    one.apply(&tx(vec![replace(c, 2..2, "2")]), None).unwrap();
    pass(&one, &mut two);
    assert_eq!(two.snapshot().flat(), [b, c]);
    assert_eq!(text(&two, c), "c12");
    assert_matches_fresh(&two, &limits);
}

#[test]
fn a_local_insert_after_a_left_out_block_lands_where_it_was_put() {
    // Past four times the limit on text: left out.
    let limits = Limits { text_bytes: 4, ..Limits::default() };
    let mut one = Store::new(registry(), 1);
    let long = add(&mut one, None, 0, &"x".repeat(20));
    let ok = add(&mut one, None, 1, "ok");
    let mut small = Store::with_limits(registry(), 2, limits.clone());
    pass(&one, &mut small);
    assert_eq!(small.snapshot().flat(), [ok]);
    let new = add(&mut small, None, 1, "new");
    assert_eq!(small.snapshot().flat(), [ok, new]);
    assert_matches_fresh(&small, &limits);
    pass(&small, &mut one);
    assert_eq!(one.snapshot().flat(), [long, ok, new]);
}

#[test]
fn removing_a_block_here_brings_in_a_block_left_out_for_the_block_limit() {
    let limits = Limits { blocks: 2, ..Limits::default() };
    let mut one = Store::new(registry(), 1);
    let a = add(&mut one, None, 0, "a");
    let b = add(&mut one, None, 1, "b");
    let c = add(&mut one, None, 2, "c");
    let mut two = Store::with_limits(registry(), 2, limits.clone());
    pass(&one, &mut two);
    assert_eq!(two.snapshot().flat(), [a, b]);
    let changes = two.apply(&tx(vec![Op::RemoveBlock { id: a }]), None).unwrap();
    assert_eq!(two.snapshot().flat(), [b, c]);
    assert_eq!(changes.removed, [a]);
    assert_eq!(changes.added, [c]);
    assert_eq!(text(&two, c), "c");
    assert_matches_fresh(&two, &limits);
    // Undo puts `a` back, and `c` is left out again.
    two.undo().unwrap();
    assert_eq!(two.snapshot().flat(), [a, b]);
    assert_matches_fresh(&two, &limits);
    two.redo().unwrap();
    assert_eq!(two.snapshot().flat(), [b, c]);
    assert_matches_fresh(&two, &limits);
    // The other replica agrees once the removal reaches it.
    pass(&two, &mut one);
    assert_eq!(one.snapshot().flat(), [b, c]);
}

#[test]
fn moving_a_block_here_brings_in_a_block_left_out_for_the_depth_limit() {
    let limits = Limits { depth: 2, ..Limits::default() };
    let mut one = Store::new(registry(), 1);
    let a = add(&mut one, None, 0, "a");
    let b = add(&mut one, Some(a), 0, "b");
    let c = add(&mut one, Some(b), 0, "c");
    let mut two = Store::with_limits(registry(), 2, limits.clone());
    pass(&one, &mut two);
    assert_eq!(two.snapshot().flat(), [a, b]);
    let to_root = Op::MoveBlock { id: b, parent: None, index: 1 };
    let changes = two.apply(&tx(vec![to_root]), None).unwrap();
    assert_eq!(two.snapshot().flat(), [a, b, c]);
    assert_eq!(two.snapshot().parent(c), Some(b));
    assert_eq!(changes.moved, [b]);
    assert_eq!(changes.added, [c]);
    assert_matches_fresh(&two, &limits);
}

#[test]
fn an_edit_that_makes_no_room_leaves_the_snapshot_as_it_is() {
    let limits = Limits { blocks: 2, ..Limits::default() };
    let mut one = Store::new(registry(), 1);
    let a = add(&mut one, None, 0, "a");
    add(&mut one, None, 1, "b");
    add(&mut one, None, 2, "c");
    let mut two = Store::with_limits(registry(), 2, limits.clone());
    pass(&one, &mut two);
    let reads = two.full_reads();
    two.apply(&tx(vec![replace(a, 1..1, "!")]), None).unwrap();
    assert_eq!(two.full_reads(), reads);
    assert_matches_fresh(&two, &limits);
}
