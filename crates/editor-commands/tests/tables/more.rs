// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The table's commands run by name, each with its refusals: moving,
//! duplicating, clearing, column settings; and where a selection goes
//! when its rows or columns do.

use editor_commands::*;
use editor_model::*;

use crate::support::TABLE;
use crate::support::*;

fn rows(doc: &Document) -> Vec<RowId> {
    table(doc).rows().to_vec()
}

fn columns(doc: &Document) -> Vec<ColumnId> {
    table(doc).columns().iter().map(|column| column.id).collect()
}

fn by(step: i64) -> PropValue {
    args(&[("by", PropValue::Int(step))])
}

#[test]
fn rows_move_up_and_down_by_one() {
    let doc = doc();
    let at = caret(key(1, 0), 1);
    let up = after(&doc, &run(&doc, &at, "table_move_rows", by(-1)).unwrap());
    assert_eq!(rows(&up), vec![row(1), row(0), row(2)]);
    let down = after(&doc, &run(&doc, &at, "table_move_rows", by(1)).unwrap());
    assert_eq!(rows(&down), vec![row(0), row(2), row(1)]);
    assert_eq!(text(&down, key(1, 0)), "1.0", "cells go with their row");
    assert_eq!(run(&doc, &caret(key(0, 0), 0), "table_move_rows", by(-1)), None, "at the top");
    assert_eq!(run(&doc, &caret(key(2, 0), 0), "table_move_rows", by(1)), None, "at the bottom");
    assert_eq!(run(&doc, &at, "table_move_rows", by(2)), None, "by one place only");
}

#[test]
fn rows_move_together_to_an_index_keeping_their_order() {
    let doc = doc_of(draft(5, 1));
    let chosen = args(&[("rows", list(&[row(3).0, row(0).0])), ("to", PropValue::Int(1))]);
    let tx = run(&doc, &caret(key(0, 0), 0), "table_move_rows", chosen).unwrap();
    assert!(
        tx.ops.iter().all(
            |op| matches!(op, Op::MoveRow { row, .. } if [row_of(0), row_of(3)].contains(row))
        )
    );
    let moved = after(&doc, &tx);
    assert_eq!(rows(&moved), vec![row(1), row(0), row(3), row(2), row(4)]);
    let none = args(&[("rows", list(&[row(0).0])), ("to", PropValue::Int(0))]);
    assert_eq!(run(&doc, &caret(key(0, 0), 0), "table_move_rows", none), None, "already there");
    let far = args(&[("rows", list(&[row(0).0])), ("to", PropValue::Int(5))]);
    assert_eq!(run(&doc, &caret(key(0, 0), 0), "table_move_rows", far), None, "past the end");
    let both = args(&[("to", PropValue::Int(1)), ("by", PropValue::Int(1))]);
    assert_eq!(run(&doc, &caret(key(0, 0), 0), "table_move_rows", both), None);
}

fn row_of(n: u128) -> RowId {
    row(n)
}

#[test]
fn columns_move_with_their_settings() {
    let mut doc = doc();
    let set = ColumnSetting::Width(Some(4.0));
    doc.apply(&Op::SetColumn { table: TABLE, column: col(2), set }).unwrap();
    let tx = run(&doc, &cells(&[0], &[2]), "table_move_columns", by(-1)).unwrap();
    let moved = after(&doc, &tx);
    assert_eq!(columns(&moved), vec![col(0), col(2), col(1)]);
    assert_eq!(table(&moved).columns()[1].width, Some(4.0));
    assert_eq!(tx.selection, Some(cells(&[0], &[2])));
}

#[test]
fn duplicated_rows_copy_their_cells_under_new_ids() {
    let doc = doc();
    let tx = run(&doc, &cells(&[0, 1], &[0]), "table_duplicate_rows", PropValue::Null).unwrap();
    let doc2 = after(&doc, &tx);
    let all = rows(&doc2);
    assert_eq!(all.len(), 5);
    assert_eq!(&all[..2], &[row(0), row(1)]);
    assert_eq!(all[4], row(2));
    for (copy, source) in [(all[2], row(0)), (all[3], row(1))] {
        assert!(![row(0), row(1), row(2)].contains(&copy));
        for c in 0..3 {
            let text = |r: RowId| table(&doc2).cell(CellKey::new(r, col(c))).cloned();
            assert_eq!(text(copy), text(source));
        }
    }
    let limits = Limits { table_rows: 4, ..Limits::default() };
    let small = doc_with_limits(draft(3, 1), limits);
    let two = args(&[("rows", list(&[row(0).0, row(1).0]))]);
    assert_eq!(run(&small, &caret(key(0, 0), 0), "table_duplicate_rows", two), None);
}

#[test]
fn duplicated_columns_copy_their_settings() {
    let mut doc = doc();
    let set = ColumnSetting::Align(Some(Align::Center));
    doc.apply(&Op::SetColumn { table: TABLE, column: col(0), set }).unwrap();
    let tx = run(&doc, &caret(key(1, 0), 0), "table_duplicate_columns", PropValue::Null).unwrap();
    let doc = after(&doc, &tx);
    let copy = table(&doc).columns()[1];
    assert!(copy.id != col(0) && copy.align == Some(Align::Center));
    assert_eq!(table(&doc).cell(CellKey::new(row(2), copy.id)).unwrap().text(), "2.0");
    assert_eq!(doc.filled_cells(), 12);
    let limits = Limits { table_cells: 10, ..Limits::default() };
    let small = doc_with_limits(draft(3, 3), limits);
    assert_eq!(run(&small, &caret(key(0, 0), 0), "table_duplicate_columns", PropValue::Null), None);
}

#[test]
fn clearing_empties_cells_and_keeps_rows_and_columns() {
    let doc = doc();
    let row_one = args(&[("rows", list(&[row(1).0]))]);
    let tx = run(&doc, &Selection::Blocks(vec![TABLE]), "table_clear", row_one).unwrap();
    let cleared = after(&doc, &tx);
    assert_eq!(cleared.filled_cells(), 6, "the whole row: every column");
    assert_eq!(rows(&cleared).len(), 3);
    let tx = run(&doc, &cells(&[0, 2], &[2]), "table_clear", PropValue::Null).unwrap();
    assert_eq!(after(&doc, &tx).filled_cells(), 7, "the selected cells");
    let at = caret(key(1, 1), 3);
    let tx = run(&doc, &at, "table_clear", PropValue::Null).unwrap();
    assert_eq!(tx.selection, Some(caret(key(1, 1), 0)), "the caret held to the cleared text");
    assert_eq!(run(&after(&doc, &tx), &at, "table_clear", PropValue::Null), None, "nothing left");
}

#[test]
fn column_settings_are_set_one_at_a_time_and_cleared_with_null() {
    let doc = doc();
    let both = args(&[
        ("column", hex(col(1).0)),
        ("width", PropValue::Float(12.5)),
        ("align", PropValue::from("center")),
    ]);
    let tx = run(&doc, &caret(key(0, 0), 0), "table_set_column", both).unwrap();
    assert_eq!(tx.ops.len(), 2, "one SetColumn for each setting");
    let set = after(&doc, &tx);
    let column = table(&set).columns()[1];
    assert_eq!((column.width, column.align), (Some(12.5), Some(Align::Center)));
    let clear = args(&[("column", hex(col(1).0)), ("width", PropValue::Null)]);
    let cleared = after(&set, &run(&set, &caret(key(0, 0), 0), "table_set_column", clear).unwrap());
    assert_eq!(table(&cleared).columns()[1].width, None);
    assert_eq!(table(&cleared).columns()[1].align, Some(Align::Center));
    let of_selection = args(&[("align", PropValue::from("right"))]);
    let tx = run(&doc, &cells(&[0], &[0, 2]), "table_set_column", of_selection).unwrap();
    assert_eq!(tx.ops.len(), 2, "every selected column");
}

#[test]
fn column_settings_are_refused_out_of_range_or_unread() {
    let doc = doc();
    let at = caret(key(0, 0), 0);
    for bad in [
        args(&[("width", PropValue::Float(1.0))]),
        args(&[("width", PropValue::Int(61))]),
        args(&[("width", PropValue::from("wide"))]),
        args(&[("align", PropValue::from("justify"))]),
        args(&[("column", hex(5)), ("align", PropValue::from("left"))]),
        PropValue::Null,
    ] {
        assert_eq!(run(&doc, &at, "table_set_column", bad.clone()), None, "{bad:?}");
    }
    let same = args(&[("align", PropValue::Null)]);
    assert_eq!(run(&doc, &at, "table_set_column", same), None, "nothing changes");
}

#[test]
fn a_selection_keeps_to_the_cells_that_are_left() {
    let doc = doc();
    let mut gone = doc.clone();
    gone.apply(&Op::RemoveRow { table: TABLE, row: row(2) }).unwrap();
    let kept = keep_selection(&doc, &gone, &caret(key(2, 1), 2));
    assert_eq!(kept, Some(caret(key(1, 1), 0)), "the row before when none follows");
    gone.apply(&Op::RemoveColumn { table: TABLE, column: col(1) }).unwrap();
    let kept = keep_selection(&doc, &gone, &caret(key(2, 1), 2));
    assert_eq!(kept, Some(caret(key(1, 2), 0)), "both gone: the nearest of each");
    let kept = keep_selection(&doc, &gone, &cells(&[2, 0], &[1, 2]));
    assert_eq!(kept, Some(cells(&[0], &[2])));
    let kept = keep_selection(&doc, &gone, &cells(&[2], &[0]));
    assert_eq!(kept, Some(Selection::Blocks(vec![TABLE])), "nothing left: the table");
    let mut no_table = doc.clone();
    no_table.apply(&Op::RemoveBlock { id: TABLE }).unwrap();
    assert_eq!(keep_selection(&doc, &no_table, &caret(key(0, 0), 0)), None);
    let text = Selection::caret(BEFORE, 1);
    assert_eq!(keep_selection(&doc, &no_table, &text), Some(text));
}
