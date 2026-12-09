// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The table limits that bind edits made here (B35).

use std::collections::BTreeMap;

use editor_model::*;

use crate::support::*;

const SMALL: Limits = Limits {
    table_rows: 3,
    table_columns: 2,
    table_cells: 5,
    document_cells: 8,
    cell_text_bytes: 8,
    cell_runs: 3,
    cell_value_depth: 2,
    ..Limits::DEFAULT
};

#[test]
fn rows_and_columns_stop_at_their_limits() {
    let mut doc = doc_limited(3, 1, SMALL);
    let op = Op::InsertRow { table: TABLE, index: 0, row: row(7) };
    refused(&mut doc, op, ModelError::Limit("table rows"));
    doc.apply(&Op::InsertColumn { table: TABLE, index: 1, column: Column::new(col(7)) }).unwrap();
    let op = Op::InsertColumn { table: TABLE, index: 0, column: Column::new(col(8)) };
    refused(&mut doc, op, ModelError::Limit("table columns"));
    // Removing and moving are always taken.
    doc.apply(&Op::MoveRow { table: TABLE, row: row(0), index: 2 }).unwrap();
    doc.apply(&Op::RemoveRow { table: TABLE, row: row(0) }).unwrap();
    doc.apply(&Op::InsertRow { table: TABLE, index: 0, row: row(7) }).unwrap();
}

#[test]
fn a_cell_is_not_filled_past_the_table_or_the_document_limit() {
    let mut doc = doc_limited(2, 2, SMALL);
    doc.apply(&Op::InsertRow { table: TABLE, index: 2, row: row(2) }).unwrap();
    doc.apply(&write(TABLE, key(2, 0), 0..0, "five")).unwrap();
    refused(&mut doc, write(TABLE, key(2, 1), 0..0, "six"), ModelError::Limit("table cells"));
    // A filled cell still takes edits; a cleared one makes room.
    doc.apply(&write(TABLE, key(2, 0), 0..4, "5")).unwrap();
    doc.apply(&write(TABLE, key(0, 0), 0..3, "")).unwrap();
    doc.apply(&write(TABLE, key(2, 1), 0..0, "six")).unwrap();
    // A second table of three: the document holds eight.
    let block = BlockDraft::new(BlockId(11), "table").table(draft(3, 1));
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
    assert_eq!(doc.filled_cells(), 8);
    doc.apply(&write(TABLE, key(0, 1), 0..3, "")).unwrap();
    let second = BlockId(11);
    let column = Column::new(col(1));
    doc.apply(&Op::InsertColumn { table: second, index: 1, column }).unwrap();
    doc.apply(&write(second, key(0, 1), 0..0, "8")).unwrap();
    assert_eq!((table(&doc).filled(), doc.filled_cells()), (4, 8));
    let op = write(TABLE, key(0, 0), 0..0, "nine");
    refused(&mut doc, op, ModelError::Limit("cells per document"));
}

#[test]
fn a_cell_holds_at_most_its_text_and_runs() {
    let mut doc = doc_limited(1, 1, SMALL);
    let op = write(TABLE, key(0, 0), 3..3, "123456");
    refused(&mut doc, op, ModelError::Limit("text per cell"));
    doc.apply(&write(TABLE, key(0, 0), 0..3, "abcdefgh")).unwrap();
    let bold = Mark::new(MarkKind::Bold, None);
    doc.apply(&Op::AddCellMark { table: TABLE, cell: key(0, 0), range: 1..2, mark: bold }).unwrap();
    let italic = Mark::new(MarkKind::Italic, None);
    let op = Op::AddCellMark { table: TABLE, cell: key(0, 0), range: 5..6, mark: italic };
    refused(&mut doc, op, ModelError::Limit("marks per cell"));
}

#[test]
fn an_atom_in_a_cell_nests_at_most_the_cell_limit() {
    let mut doc = doc_limited(1, 1, SMALL);
    let deep = |levels: usize| {
        (0..levels).fold(PropValue::Int(1), |value, _| PropValue::List(vec![value]))
    };
    let atom = |levels| {
        let attrs = BTreeMap::from([("deep".to_owned(), deep(levels))]);
        InlineText::atom(Atom { kind: "mention".into(), attrs }, Marks::default())
    };
    let op = Op::ReplaceCellText { table: TABLE, cell: key(0, 0), range: 0..0, with: atom(3) };
    refused(&mut doc, op, ModelError::Limit("value nesting in a cell"));
    let op = Op::ReplaceCellText { table: TABLE, cell: key(0, 0), range: 0..0, with: atom(2) };
    doc.apply(&op).unwrap();
}

#[test]
fn a_table_past_a_limit_is_not_inserted_here() {
    let insert = |draft: TableDraft| {
        let mut doc = Document::with_limits(registry(), SMALL);
        insert_table(&mut doc, draft)
    };
    assert_eq!(insert(draft(4, 1)), Err(ModelError::Limit("table rows")));
    assert_eq!(insert(draft(1, 3)), Err(ModelError::Limit("table columns")));
    assert_eq!(insert(draft(3, 2)), Err(ModelError::Limit("table cells")));
    let long = draft(1, 1).cell(key(0, 0), InlineText::plain("123456789"));
    let long = TableDraft { cells: long.cells[1..].to_vec(), ..long };
    assert_eq!(insert(long), Err(ModelError::Limit("text per cell")));
    let mut doc = doc_limited(2, 2, SMALL);
    let block = BlockDraft::new(BlockId(11), "table").table(draft(3, 2));
    let mut roomy = SMALL;
    roomy.table_cells = 6;
    let mut doc_roomy = Document::with_limits(registry(), roomy);
    insert_table(&mut doc_roomy, draft(2, 2)).unwrap();
    let op = Op::InsertBlock { parent: None, index: 0, block };
    assert_eq!(doc_roomy.apply(&op), Err(ModelError::Limit("cells per document")));
    assert_eq!(doc.apply(&op), Err(ModelError::Limit("table cells")));
}

#[test]
fn a_table_taken_in_past_a_limit_is_flagged_and_may_shrink() {
    let mut doc = Document::with_limits(registry(), SMALL);
    let block = BlockDraft::new(TABLE, "table").table(draft(5, 1));
    doc.adopt(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
    assert_eq!(doc.over_limit(TABLE), Some("table rows"));
    doc.apply(&Op::RemoveRow { table: TABLE, row: row(0) }).unwrap();
    let op = Op::InsertRow { table: TABLE, index: 0, row: row(0) };
    refused(&mut doc, op, ModelError::Limit("table rows"));
    let mut doc = Document::with_limits(registry(), SMALL);
    let block = BlockDraft::new(TABLE, "table").table(draft(1, 4));
    doc.adopt(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
    assert_eq!(doc.over_limit(TABLE), Some("table columns"));
    let mut doc = Document::with_limits(registry(), SMALL);
    let block = BlockDraft::new(TABLE, "table").table(draft(3, 2));
    doc.adopt(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
    assert_eq!(doc.over_limit(TABLE), Some("table cells"));
    assert_eq!(doc_with(1, 1).over_limit(TABLE), None);
}
