// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Table edits made at once on two replicas, and undone.

use editor_model::*;

use crate::support::*;

#[test]
fn the_same_empty_cell_filled_on_both_keeps_both_and_an_undo_keeps_the_other() {
    let mut a = store_with(1, 1, 1);
    edit(&mut a, Op::InsertRow { table: TABLE, index: 1, row: row(1) });
    let mut b = replica_of(&a, 2);
    edit(&mut a, write(key(1, 0), 0..0, "A"));
    edit(&mut b, write(key(1, 0), 0..0, "B"));
    sync(&mut a, &mut b);
    let both = text(&a, key(1, 0));
    assert!(both == "AB" || both == "BA", "{both}");
    assert_eq!(text(&b, key(1, 0)), both);
    a.undo().unwrap();
    sync(&mut a, &mut b);
    assert_eq!(text(&a, key(1, 0)), "B");
    assert_eq!(text(&b, key(1, 0)), "B");
    assert_reopens(&a);
}

#[test]
fn a_remote_keystroke_reads_one_cell() {
    let mut a = store_with(1, 20, 5);
    let mut b = replica_of(&a, 2);
    let reads = a.full_reads();
    edit(&mut b, write(key(7, 3), 0..0, ">"));
    let changes = a.import(&b.export_since(&a.version()).unwrap()).unwrap();
    assert_eq!(a.full_reads(), reads);
    assert_eq!(changes.changed, vec![TABLE]);
    assert_eq!(changes.cells, vec![(TABLE, key(7, 3), 0..1)]);
    assert_eq!(text(&a, key(7, 3)), ">7.3");
    // A first edit of a cell, and rows and columns, too.
    edit(&mut b, Op::InsertRow { table: TABLE, index: 0, row: row(30) });
    edit(&mut b, write(key(30, 4), 0..0, "new"));
    edit(&mut b, Op::InsertColumn { table: TABLE, index: 5, column: Column::new(col(9)) });
    let changes = a.import(&b.export_since(&a.version()).unwrap()).unwrap();
    assert_eq!(a.full_reads(), reads);
    assert_eq!(changes.rows, vec![TABLE]);
    assert_eq!(text(&a, key(30, 4)), "new");
    assert_eq!(a.snapshot().get(TABLE), b.snapshot().get(TABLE));
}

#[test]
fn a_row_and_a_column_inserted_at_once_cross_in_an_empty_cell() {
    let mut a = store_with(1, 2, 2);
    let mut b = replica_of(&a, 2);
    edit(&mut a, Op::InsertRow { table: TABLE, index: 1, row: row(7) });
    edit(&mut b, Op::InsertColumn { table: TABLE, index: 0, column: Column::new(col(7)) });
    sync(&mut a, &mut b);
    assert_eq!(table(&a).rows().len(), 3);
    assert_eq!(table(&a).columns().len(), 3);
    assert_eq!(table(&a).cell(key(7, 7)), None);
    assert_eq!(a.snapshot().get(TABLE), b.snapshot().get(TABLE));
}

#[test]
fn an_undone_row_removal_keeps_text_typed_elsewhere() {
    let mut a = store_with(1, 3, 2);
    let mut b = replica_of(&a, 2);
    edit(&mut a, Op::RemoveRow { table: TABLE, row: row(1) });
    edit(&mut b, write(key(1, 1), 3..3, " there"));
    sync(&mut a, &mut b);
    assert!(!table(&a).has_row(row(1)));
    a.undo().unwrap();
    sync(&mut a, &mut b);
    assert_eq!(text(&a, key(1, 1)), "1.1 there");
    assert_eq!(a.snapshot().get(TABLE), b.snapshot().get(TABLE));
    assert_reopens(&b);
}

#[test]
fn removed_on_both_undone_on_both_and_removed_again() {
    let mut a = store_with(1, 3, 1);
    let mut b = replica_of(&a, 2);
    edit(&mut a, Op::RemoveRow { table: TABLE, row: row(1) });
    edit(&mut b, Op::RemoveRow { table: TABLE, row: row(1) });
    sync(&mut a, &mut b);
    a.undo().unwrap();
    b.undo().unwrap();
    sync(&mut a, &mut b);
    // The list may hold the ID twice; it counts once, at its first place.
    assert_eq!(table(&a).rows(), &[row(0), row(1), row(2)]);
    assert_eq!(a.snapshot().get(TABLE), b.snapshot().get(TABLE));
    edit(&mut a, Op::MoveRow { table: TABLE, row: row(1), index: 2 });
    sync(&mut a, &mut b);
    assert_eq!(table(&b).rows(), &[row(0), row(2), row(1)]);
    edit(&mut b, Op::RemoveRow { table: TABLE, row: row(1) });
    sync(&mut a, &mut b);
    assert_eq!(table(&a).rows(), &[row(0), row(2)]);
    assert_eq!(a.snapshot().get(TABLE), b.snapshot().get(TABLE));
    assert_reopens(&a);
}

#[test]
fn a_table_deleted_and_brought_back_shows_what_was_typed_meanwhile() {
    let mut a = store_with(1, 2, 2);
    let mut b = replica_of(&a, 2);
    edit(&mut a, Op::RemoveBlock { id: TABLE });
    edit(&mut b, write(key(0, 1), 0..3, "typed"));
    edit(&mut b, write(key(1, 1), 3..3, "!"));
    sync(&mut a, &mut b);
    assert!(a.snapshot().get(TABLE).is_none());
    a.undo().unwrap();
    eprintln!("a after undo: {:?}", text(&a, key(0, 1)));
    eprintln!("a reopened: {:?}", text(&replica_of(&a, 98), key(0, 1)));
    sync(&mut a, &mut b);
    eprintln!("b: {:?} a reopened {:?}", text(&b, key(0, 1)), text(&replica_of(&a, 98), key(0, 1)));
    assert_eq!(text(&a, key(0, 1)), "typed");
    assert_eq!(text(&b, key(1, 1)), "1.1!");
    assert_eq!(a.snapshot().get(TABLE), b.snapshot().get(TABLE));
    assert_reopens(&a);
}
