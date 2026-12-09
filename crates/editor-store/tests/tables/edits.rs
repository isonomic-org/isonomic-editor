// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Table edits written to the replica and read back.

use editor_model::*;

use crate::support::*;

#[test]
fn a_table_and_its_cells_are_saved_and_read_back() {
    let store = store_with(1, 3, 2);
    assert_eq!(table(&store).rows(), &[row(0), row(1), row(2)]);
    assert_eq!(text(&store, key(2, 1)), "2.1");
    assert_eq!(store.snapshot().filled_cells(), 6);
    assert_reopens(&store);
}

#[test]
fn every_table_operation_is_saved() {
    let mut store = store_with(1, 2, 2);
    let column = Column::new(col(5)).width(7.5).align(Align::Right);
    for op in [
        Op::InsertRow { table: TABLE, index: 1, row: row(5) },
        Op::MoveRow { table: TABLE, row: row(0), index: 2 },
        Op::InsertColumn { table: TABLE, index: 0, column },
        Op::MoveColumn { table: TABLE, column: col(0), index: 2 },
        Op::SetColumn { table: TABLE, column: col(1), set: ColumnSetting::Width(Some(3.0)) },
        Op::SetColumn { table: TABLE, column: col(5), set: ColumnSetting::Align(None) },
        write(key(5, 5), 0..0, "new"),
        write(key(1, 0), 1..3, "-one"),
        Op::AddCellMark {
            table: TABLE,
            cell: key(5, 5),
            range: 0..2,
            mark: Mark::new(MarkKind::Bold, None),
        },
        Op::RemoveColumn { table: TABLE, column: col(1) },
        Op::RemoveRow { table: TABLE, row: row(1) },
    ] {
        let before = store.snapshot();
        store.apply(&tx(vec![op.clone()]), None).unwrap();
        assert_ne!(before.get(TABLE), store.snapshot().get(TABLE), "{op:?}");
        assert_reopens(&store);
    }
    let table = table(&store);
    assert_eq!(table.rows(), &[row(5), row(0)]);
    let columns: Vec<ColumnId> = table.columns().iter().map(|c| c.id).collect();
    assert_eq!(columns, vec![col(5), col(0)]);
    assert_eq!(table.column(col(5)), Some(&Column::new(col(5)).width(7.5)));
    assert!(table.cell(key(5, 5)).unwrap().range_has(0..2, MarkKind::Bold));
    assert_eq!(table.cell(key(1, 0)), None);
}

#[test]
fn a_change_names_the_cells_and_lists_it_changed() {
    let mut store = store_with(1, 2, 2);
    let changes = edit(&mut store, write(key(1, 1), 3..3, "!"));
    assert_eq!(changes.changed, vec![TABLE]);
    assert_eq!(changes.cells, vec![(TABLE, key(1, 1), 3..4)]);
    assert!(changes.rows.is_empty() && changes.text.is_empty());
    let changes = edit(&mut store, Op::InsertRow { table: TABLE, index: 0, row: row(9) });
    assert_eq!(changes.rows, vec![TABLE]);
    let undone = store.undo().unwrap().changes;
    assert_eq!(undone.rows, vec![TABLE]);
    let undone = store.undo().unwrap().changes;
    assert_eq!(undone.cells, vec![(TABLE, key(1, 1), 3..3)]);
    assert_eq!(text(&store, key(1, 1)), "1.1");
}

#[test]
fn each_table_edit_is_undone_and_redone() {
    let mut store = store_with(1, 2, 2);
    let start = store.snapshot();
    let ops = [
        Op::InsertRow { table: TABLE, index: 2, row: row(4) },
        write(key(4, 0), 0..0, "first"),
        Op::RemoveColumn { table: TABLE, column: col(0) },
        Op::MoveRow { table: TABLE, row: row(4), index: 0 },
        Op::SetColumn { table: TABLE, column: col(1), set: ColumnSetting::Width(Some(9.0)) },
    ];
    let mut states = vec![start.clone()];
    for op in ops {
        edit(&mut store, op);
        states.push(store.snapshot());
    }
    for state in states.iter().rev().skip(1) {
        store.undo().unwrap();
        assert_eq!(store.snapshot().get(TABLE), state.get(TABLE));
        assert_reopens(&store);
    }
    for state in states.iter().skip(1) {
        store.redo().unwrap();
        assert_eq!(store.snapshot().get(TABLE), state.get(TABLE));
    }
}

#[test]
fn a_refused_cell_edit_makes_no_entry_and_keeps_the_last_step() {
    let mut store = store_with(1, 1, 2);
    edit(&mut store, Op::InsertRow { table: TABLE, index: 1, row: row(1) });
    let version = store.version();
    // The second edit is refused, so the first cell's entry is not made.
    let ops = vec![write(key(1, 0), 0..0, "x"), write(key(1, 0), 9..9, "y")];
    assert!(store.apply(&tx(ops), None).is_err());
    assert_eq!(store.version(), version);
    store.undo().unwrap();
    assert_eq!(table(&store).rows(), &[row(0)]);
}

#[test]
fn a_table_inserted_and_removed_in_one_step_comes_back_whole() {
    let mut store = store_with(1, 2, 2);
    edit(&mut store, Op::RemoveBlock { id: TABLE });
    assert!(store.snapshot().get(TABLE).is_none());
    assert_eq!(store.snapshot().filled_cells(), 0);
    store.undo().unwrap();
    assert_eq!(text(&store, key(1, 0)), "1.0");
    assert_eq!(store.snapshot().filled_cells(), 4);
    assert_reopens(&store);
}

/// What one filled cell costs in saved bytes, beyond its text: its key
/// in the cell map, the marker that names its text object, and the
/// object. Measured over a table of 200 by 5 whose cells hold a word.
#[test]
fn saved_bytes_per_cell() {
    let bare = |cells: bool| {
        let mut store = editor_store::Store::new(registry(), 1);
        let rows: Vec<RowId> = (0..200).map(row).collect();
        let columns: Vec<Column> = (0..5).map(|c| Column::new(col(c))).collect();
        let mut draft = TableDraft::new(rows, columns);
        if cells {
            for r in 0..200 {
                for c in 0..5 {
                    draft = draft.cell(key(r, c), InlineText::plain("word"));
                }
            }
        }
        let block = BlockDraft::new(TABLE, "table").table(draft);
        store.apply(&tx(vec![Op::InsertBlock { parent: None, index: 0, block }]), None).unwrap();
        store.export_snapshot().unwrap().len()
    };
    let per_cell = (bare(true) - bare(false)) / 1000;
    eprintln!("saved bytes per filled cell, its four bytes of text included: {per_cell}");
    assert!(per_cell < 100, "{per_cell} bytes a cell");
}

/// A replica that opens its own saved bytes again draws no row or
/// column ID the table names, also of rows and columns removed since.
#[test]
fn row_and_column_ids_are_never_drawn_again() {
    let mut store = editor_store::Store::new(registry(), 1);
    let (row, gone) = (store.ids().next_row(), store.ids().next_row());
    let column = store.ids().next_column();
    let draft = TableDraft::new(vec![row, gone], vec![Column::new(column)])
        .cell(CellKey::new(gone, column), InlineText::plain("kept"));
    let block = BlockDraft::new(TABLE, "table").table(draft);
    store.apply(&tx(vec![Op::InsertBlock { parent: None, index: 0, block }]), None).unwrap();
    edit(&mut store, Op::RemoveRow { table: TABLE, row: gone });
    let mut again =
        editor_store::Store::open(registry(), 1, &store.export_snapshot().unwrap()).unwrap();
    for _ in 0..3 {
        let next = again.ids().next_row().0;
        assert!(![row.0, gone.0, column.0].contains(&next), "{next} drawn again");
    }
}
