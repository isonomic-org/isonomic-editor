// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The text of cells: edits, marks, revisions and snapshots.

use editor_model::*;

use crate::support::*;

#[test]
fn a_cell_is_written_cleared_and_counted() {
    let mut doc = doc_with(2, 2);
    doc.apply(&Op::InsertRow { table: TABLE, index: 2, row: row(5) }).unwrap();
    doc.apply(&write(TABLE, key(5, 1), 0..0, "new")).unwrap();
    assert_eq!(text(&doc, key(5, 1)), "new");
    assert_eq!((table(&doc).filled(), doc.filled_cells()), (5, 5));
    doc.apply(&write(TABLE, key(5, 1), 1..3, "ow")).unwrap();
    assert_eq!(text(&doc, key(5, 1)), "now");
    // Cleared, it is an empty cell again.
    doc.apply(&write(TABLE, key(5, 1), 0..3, "")).unwrap();
    assert_eq!(table(&doc).cell(key(5, 1)), None);
    assert_eq!((table(&doc).filled(), doc.filled_cells()), (4, 4));
}

#[test]
fn a_cell_edit_bumps_its_cell_its_row_the_table_and_its_ancestors_only() {
    let mut doc = doc_with(2, 2);
    let (cell, other) = (table(&doc).revision(key(0, 0)), table(&doc).revision(key(1, 0)));
    let (row0, row1) = (table(&doc).row_revision(row(0)), table(&doc).row_revision(row(1)));
    let (block, para) = (doc.rev(TABLE), doc.rev(PARA));
    doc.apply(&write(TABLE, key(0, 0), 3..3, "!")).unwrap();
    let table = table(&doc);
    assert!(table.revision(key(0, 0)) > cell);
    assert!(table.row_revision(row(0)) > row0);
    assert!(doc.rev(TABLE) > block);
    assert_eq!(table.revision(key(1, 0)), other);
    assert_eq!(table.row_revision(row(1)), row1);
    assert_eq!(table.revision(key(0, 1)), cell);
    assert_eq!(doc.rev(PARA), para);
}

#[test]
fn a_snapshot_before_a_cell_edit_is_unchanged_by_it() {
    let mut doc = doc_with(30, 4);
    let before = doc.clone();
    doc.apply(&write(TABLE, key(7, 2), 0..3, "changed")).unwrap();
    doc.apply(&Op::RemoveRow { table: TABLE, row: row(3) }).unwrap();
    assert_eq!(text(&before, key(7, 2)), "7.2");
    assert_eq!(text(&before, key(3, 0)), "3.0");
    assert_eq!(table(&before).rows().len(), 30);
    assert_eq!(before.filled_cells(), 120);
    assert_eq!(text(&doc, key(7, 2)), "changed");
}

#[test]
fn cell_marks_are_added_and_removed() {
    let mut doc = doc_with(1, 1);
    let mark = Mark::new(MarkKind::Bold, None);
    doc.apply(&Op::AddCellMark { table: TABLE, cell: key(0, 0), range: 0..1, mark: mark.clone() })
        .unwrap();
    let inline = table(&doc).cell(key(0, 0)).unwrap().clone();
    assert!(inline.range_has(0..1, MarkKind::Bold));
    assert!(!inline.range_has(1..3, MarkKind::Bold));
    let kind = MarkKind::Bold;
    doc.apply(&Op::RemoveCellMark { table: TABLE, cell: key(0, 0), range: 0..3, kind }).unwrap();
    assert!(!table(&doc).cell(key(0, 0)).unwrap().range_has(0..1, MarkKind::Bold));
    // A mark over nothing in an empty cell leaves it empty.
    doc.apply(&Op::InsertColumn { table: TABLE, index: 1, column: Column::new(col(4)) }).unwrap();
    let op = Op::AddCellMark { table: TABLE, cell: key(0, 4), range: 0..0, mark };
    doc.apply(&op).unwrap();
    assert_eq!(table(&doc).cell(key(0, 4)), None);
}

#[test]
fn cell_edits_that_do_not_fit_are_refused_whole() {
    let mut doc = doc_with(2, 2);
    doc.apply(&write(TABLE, key(0, 0), 0..3, "e\u{301}")).unwrap();
    let off = write(TABLE, key(0, 0), 1..1, "x");
    refused(&mut doc, off, ModelError::BadRange);
    refused(&mut doc, write(TABLE, key(0, 0), 0..9, ""), ModelError::BadRange);
    #[allow(clippy::reversed_empty_ranges)]
    let backwards = write(TABLE, key(0, 0), 2..1, "");
    refused(&mut doc, backwards, ModelError::BadRange);
    refused(&mut doc, write(TABLE, key(9, 0), 0..0, "x"), ModelError::UnknownCell(key(9, 0)));
    refused(&mut doc, write(TABLE, key(0, 9), 0..0, "x"), ModelError::UnknownCell(key(0, 9)));
    refused(&mut doc, write(PARA, key(0, 0), 0..0, "x"), ModelError::NotTable(PARA));
    let mark = Mark::new(MarkKind::Italic, None);
    let op = Op::AddCellMark { table: TABLE, cell: key(1, 1), range: 0..4, mark: mark.clone() };
    refused(&mut doc, op, ModelError::BadRange);
    // A table's own text is not there to edit.
    let own = Op::ReplaceText { id: TABLE, range: 0..0, with: InlineText::plain("x") };
    refused(&mut doc, own, ModelError::NoText);
    let own = Op::AddMark { id: TABLE, range: 0..0, mark };
    refused(&mut doc, own, ModelError::NoText);
}

#[test]
fn removing_a_table_takes_its_cells_out_of_the_document_count() {
    let mut doc = doc_with(3, 3);
    let second = BlockDraft::new(BlockId(11), "table").table(draft(2, 1));
    doc.apply(&Op::InsertBlock { parent: None, index: 1, block: second }).unwrap();
    assert_eq!(doc.filled_cells(), 11);
    doc.apply(&Op::RemoveBlock { id: TABLE }).unwrap();
    assert_eq!(doc.filled_cells(), 2);
}

#[test]
fn ids_for_rows_and_columns_come_from_the_id_source() {
    let mut ids = SeqIds::new(3);
    let (block, row, column) = (ids.next_id(), ids.next_row(), ids.next_column());
    assert_ne!(block.0, row.0);
    assert_ne!(row.0, column.0);
    assert_eq!(row.0 >> 64, 3);
}
