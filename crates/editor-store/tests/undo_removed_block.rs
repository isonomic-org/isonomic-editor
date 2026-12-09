// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Undo of a removed block, with typing from another replica. This pins
//! the behaviour B5 documents: the block comes back as it was removed.
//! Typing that reached this replica before the undo is taken back with
//! it; typing that reaches it after the undo is kept. Every replica ends
//! the same. The intended behaviour keeps both (the block comes back in
//! its merged state); the first test changes to expect that when it does.

mod common;

use common::*;
use editor_model::*;
use editor_store::Store;

fn two_replicas() -> (Store, Store, BlockId) {
    let mut one = Store::new(registry(), 1);
    let a = add(&mut one, None, 0, "shared");
    add(&mut one, None, 1, "after");
    let two = Store::open(registry(), 2, &one.export_snapshot().unwrap()).unwrap();
    (one, two, a)
}

#[test]
fn typing_that_arrived_before_the_undo_of_a_removal_is_dropped_on_both() {
    let (mut one, mut two, a) = two_replicas();
    one.apply(&tx(vec![Op::RemoveBlock { id: a }]), None).unwrap();
    two.apply(&tx(vec![replace(a, 6..6, " typed")]), None).unwrap();
    sync(&mut one, &mut two);
    assert!(one.snapshot().get(a).is_none() && two.snapshot().get(a).is_none());
    one.undo().unwrap();
    sync(&mut one, &mut two);
    // The block is back on both, without the other replica's typing.
    assert_eq!(text(&one, a), "shared");
    assert_eq!(text(&two, a), "shared");
    assert_same(&one.snapshot(), &two.snapshot());
    assert_matches_bytes(&one);
    assert_matches_bytes(&two);
}

#[test]
fn typing_that_arrives_after_the_undo_of_a_removal_is_kept() {
    let (mut one, mut two, a) = two_replicas();
    one.apply(&tx(vec![Op::RemoveBlock { id: a }]), None).unwrap();
    two.apply(&tx(vec![replace(a, 6..6, " typed")]), None).unwrap();
    one.undo().unwrap();
    sync(&mut one, &mut two);
    assert_eq!(text(&one, a), "shared typed");
    assert_eq!(text(&two, a), "shared typed");
    assert_same(&one.snapshot(), &two.snapshot());
    assert_matches_bytes(&one);
    assert_matches_bytes(&two);
}
