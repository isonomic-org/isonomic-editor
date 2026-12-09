// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a replica holds back and flags stays what a fresh load of its
//! own bytes gives after edits that change only part of what counts: a
//! column removed here, a row listed or unlisted past the limit
//! elsewhere.

use editor_model::*;

use crate::support::*;

#[test]
fn a_column_removed_here_lets_go_of_its_held_back_cells() {
    let limits = Limits { table_cells: 6, ..Limits::DEFAULT };
    let a = store_with(1, 3, 3);
    let mut b = open_under(&a, 2, &limits);
    assert!(table(&b).held_back(key(2, 2)));
    edit(&mut b, Op::RemoveColumn { table: TABLE, column: col(0) });
    let t = table(&b);
    assert_eq!(t.filled(), 6);
    assert!(!t.held_back(key(2, 2)));
    assert_eq!(text(&b, key(2, 2)), "2.2");
    assert_eq!(b.snapshot().over_limit(TABLE), None);
    assert_fresh_under(&b, &limits);
    b.undo().unwrap();
    assert!(table(&b).held_back(key(2, 2)));
    assert_fresh_under(&b, &limits);
}

fn import(from: &editor_store::Store, to: &mut editor_store::Store) {
    to.import(&from.export_since(&to.version()).unwrap()).unwrap();
}

#[test]
fn a_row_listed_past_the_limit_elsewhere_flags_the_table_and_its_removal_clears_it() {
    let limits = Limits { table_rows: 3, ..Limits::DEFAULT };
    let mut a = store_with(1, 3, 2);
    let mut b = open_under(&a, 2, &limits);
    assert_eq!(b.snapshot().over_limit(TABLE), None);
    edit(&mut a, Op::InsertRow { table: TABLE, index: 3, row: row(3) });
    import(&a, &mut b);
    assert_eq!(table(&b).rows(), &[row(0), row(1), row(2)]);
    assert_eq!(b.snapshot().over_limit(TABLE), Some("table rows"));
    assert_fresh_under(&b, &limits);
    edit(&mut a, Op::RemoveRow { table: TABLE, row: row(3) });
    import(&a, &mut b);
    assert_eq!(b.snapshot().over_limit(TABLE), None);
    assert_fresh_under(&b, &limits);
}

#[test]
fn a_column_listed_past_the_limit_elsewhere_flags_the_table_and_its_removal_clears_it() {
    let limits = Limits { table_columns: 2, ..Limits::DEFAULT };
    let mut a = store_with(1, 2, 2);
    let mut b = open_under(&a, 2, &limits);
    let column = Column::new(col(2));
    edit(&mut a, Op::InsertColumn { table: TABLE, index: 2, column });
    import(&a, &mut b);
    assert_eq!(b.snapshot().over_limit(TABLE), Some("table columns"));
    assert_fresh_under(&b, &limits);
    edit(&mut a, Op::RemoveColumn { table: TABLE, column: col(2) });
    import(&a, &mut b);
    assert_eq!(b.snapshot().over_limit(TABLE), None);
    assert_fresh_under(&b, &limits);
}

#[test]
fn text_typed_elsewhere_in_a_column_removed_here_flags_nothing() {
    let limits = Limits { cell_text_bytes: 4, ..Limits::DEFAULT };
    let mut b = store_with(1, 2, 2);
    let mut a = open_under(&b, 2, &limits);
    edit(&mut a, Op::RemoveColumn { table: TABLE, column: col(0) });
    edit(&mut b, write(key(0, 0), 0..0, "long "));
    import(&b, &mut a);
    assert_eq!(a.snapshot().over_limit(TABLE), None);
    assert_fresh_under(&a, &limits);
}
