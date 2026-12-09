// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Saved bytes open under the limits the caller gives: what is left out
//! and which edits are refused follow them, not the defaults.

mod common;

use common::*;
use editor_model::*;
use editor_store::Store;

fn insert(store: &mut Store, index: usize) -> Result<Changes, editor_store::StoreError> {
    let id = store.ids().next_id();
    store.apply(&tx(vec![Op::InsertBlock { parent: None, index, block: para(id, "n") }]), None)
}

#[test]
fn opening_with_lower_limits_leaves_out_what_does_not_fit() {
    let mut one = Store::new(registry(), 1);
    let ids: Vec<_> = (0..5).map(|i| add(&mut one, None, i, &format!("b{i}"))).collect();
    let bytes = one.export_snapshot().unwrap();
    let limits = Limits { blocks: 3, ..Limits::default() };
    let mut small = Store::open_with_limits(registry(), 2, &bytes, limits.clone()).unwrap();
    // The IDs of blocks left out are never handed out again.
    assert!(!ids.contains(&small.ids().next_id()));
    assert_eq!(small.snapshot().flat(), ids[..3]);
    assert_matches_limits(&small, &limits);
    // Edits are held to the same limits.
    assert!(insert(&mut small, 0).is_err());
    assert_eq!(small.snapshot().flat(), ids[..3]);
    // `open` keeps the defaults.
    let plain = Store::open(registry(), 3, &bytes).unwrap();
    assert_eq!(plain.snapshot().flat(), ids);
}

#[test]
fn opening_with_raised_limits_keeps_what_the_saving_store_allowed() {
    let wide = Limits { text_bytes: 64, ..Limits::default() };
    let mut one = Store::with_limits(registry(), 1, wide.clone());
    let a = add(&mut one, None, 0, "a");
    let long = "x".repeat(40);
    one.apply(&tx(vec![replace(a, 1..1, &long)]), None).unwrap();
    let bytes = one.export_snapshot().unwrap();
    let narrow = Limits { text_bytes: 16, ..Limits::default() };
    // Under a lower text limit the block is held as saved and flagged.
    let held = Store::open_with_limits(registry(), 2, &bytes, narrow).unwrap();
    assert_eq!(held.snapshot().over_limit(a), Some("text per block"));
    // Under the saving store's limits it is not, and it can still grow.
    let mut same = Store::open_with_limits(registry(), 3, &bytes, wide.clone()).unwrap();
    assert_eq!(same.snapshot().over_limit(a), None);
    same.apply(&tx(vec![replace(a, 0..0, "more")]), None).unwrap();
    assert_eq!(text(&same, a), format!("morea{long}"));
    assert_matches_limits(&same, &wide);
}
