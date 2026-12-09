// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a keystroke in a cell costs does not grow with the table: the
//! rows, columns and cells walked by a local keystroke, and by taking
//! in one from another replica, are the same in a table of 10,000 rows
//! as in one of 10.

use editor_model::table_steps;

use crate::support::*;

/// The rows, columns and cells walked by a local keystroke in a cell
/// and by taking in a keystroke from another replica.
fn walked(rows: u128) -> (u64, u64) {
    let mut a = store_with(1, rows, 5);
    let mut b = replica_of(&a, 2);
    let start = table_steps();
    edit(&mut a, write(key(rows / 2, 3), 0..0, "x"));
    let local = table_steps() - start;
    edit(&mut b, write(key(rows / 2, 1), 0..0, "y"));
    let bytes = b.export_since(&a.version()).unwrap();
    let start = table_steps();
    a.import(&bytes).unwrap();
    let remote = table_steps() - start;
    assert_eq!(text(&a, key(rows / 2, 1)), format!("y{}.1", rows / 2));
    (local, remote)
}

#[test]
fn a_keystroke_in_a_cell_costs_the_same_in_a_large_table() {
    let small = walked(10);
    let large = walked(10_000);
    assert_eq!(large, small, "walked in 10,000 rows against 10");
}
