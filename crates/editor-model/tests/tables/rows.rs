// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Inserting tables, and their rows and columns.

use editor_model::*;

use crate::support::*;

#[test]
fn a_table_is_inserted_with_its_rows_columns_and_cells() {
    let doc = doc_with(2, 3);
    let table = table(&doc);
    assert_eq!(table.rows(), &[row(0), row(1)]);
    let columns: Vec<ColumnId> = table.columns().iter().map(|c| c.id).collect();
    assert_eq!(columns, vec![col(0), col(1), col(2)]);
    assert_eq!(text(&doc, key(1, 2)), "1.2");
    assert_eq!((table.filled(), doc.filled_cells()), (6, 6));
    assert!(!table.held_back(key(0, 0)));
    let block = doc.get(TABLE).unwrap();
    assert_eq!((block.content.text(), block.content.has_text()), ("", false));
    assert!(block.content.to_inline().is_empty());
}

#[test]
fn a_table_without_a_draft_is_empty_and_empty_cells_are_no_cells() {
    let mut doc = Document::new(registry());
    let block = BlockDraft::new(TABLE, "table");
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
    assert_eq!(table(&doc).rows(), &[] as &[RowId]);
    assert!(table(&doc).columns().is_empty());
    let mut doc = Document::new(registry());
    let draft = draft(1, 1).cell(key(0, 1), InlineText::new());
    let draft = TableDraft { columns: vec![Column::new(col(0)), Column::new(col(1))], ..draft };
    insert_table(&mut doc, draft).unwrap();
    assert_eq!(table(&doc).filled(), 1);
    assert_eq!(table(&doc).cell(key(0, 1)), None);
    assert_eq!(table(&doc).revision(key(0, 1)), 0);
}

#[test]
fn drafts_that_do_not_hold_together_are_refused() {
    let mut doc = Document::new(registry());
    let mut bad = draft(2, 2);
    bad.rows.push(row(0));
    assert_eq!(insert_table(&mut doc, bad), Err(ModelError::DuplicateRow(row(0))));
    let mut bad = draft(2, 2);
    bad.columns.push(Column::new(col(1)));
    assert_eq!(insert_table(&mut doc, bad), Err(ModelError::DuplicateColumn(col(1))));
    let bad = draft(2, 2).cell(key(1, 1), InlineText::plain("again"));
    assert_eq!(insert_table(&mut doc, bad), Err(ModelError::DuplicateCell(key(1, 1))));
    let bad = draft(2, 2).cell(key(5, 1), InlineText::plain("x"));
    assert_eq!(insert_table(&mut doc, bad), Err(ModelError::UnknownCell(key(5, 1))));
    let bad = draft(2, 2).cell(key(1, 5), InlineText::plain("x"));
    assert_eq!(insert_table(&mut doc, bad), Err(ModelError::UnknownCell(key(1, 5))));
    let mut bad = draft(1, 1);
    bad.columns[0].width = Some(1.0);
    assert!(matches!(insert_table(&mut doc, bad), Err(ModelError::Unfit(_))));
    // A table is given only to a table block.
    let block = BlockDraft::new(PARA, kinds::PARAGRAPH).table(draft(1, 1));
    let op = Op::InsertBlock { parent: None, index: 0, block };
    assert_eq!(doc.apply(&op), Err(ModelError::NotTable(PARA)));
    assert!(doc.is_empty());
}

#[test]
fn rows_are_inserted_moved_and_removed_with_their_cells() {
    let mut doc = doc_with(3, 2);
    doc.apply(&Op::InsertRow { table: TABLE, index: 1, row: row(9) }).unwrap();
    assert_eq!(table(&doc).rows(), &[row(0), row(9), row(1), row(2)]);
    assert_eq!(table(&doc).cell(key(9, 0)), None);
    // The index counts the rows after the row has left.
    doc.apply(&Op::MoveRow { table: TABLE, row: row(0), index: 3 }).unwrap();
    assert_eq!(table(&doc).rows(), &[row(9), row(1), row(2), row(0)]);
    assert_eq!(text(&doc, key(0, 1)), "0.1");
    doc.apply(&Op::RemoveRow { table: TABLE, row: row(1) }).unwrap();
    assert_eq!(table(&doc).rows(), &[row(9), row(2), row(0)]);
    assert_eq!(table(&doc).cell(key(1, 0)), None);
    assert_eq!((table(&doc).filled(), doc.filled_cells()), (4, 4));
    assert_eq!(table(&doc).row_revision(row(1)), 0);
}

#[test]
fn row_edits_that_do_not_fit_are_refused_whole() {
    let mut doc = doc_with(2, 2);
    let t = TABLE;
    refused(
        &mut doc,
        Op::InsertRow { table: t, index: 0, row: row(1) },
        ModelError::DuplicateRow(row(1)),
    );
    refused(&mut doc, Op::InsertRow { table: t, index: 3, row: row(7) }, ModelError::BadIndex);
    refused(&mut doc, Op::RemoveRow { table: t, row: row(7) }, ModelError::UnknownRow(row(7)));
    refused(
        &mut doc,
        Op::MoveRow { table: t, row: row(7), index: 0 },
        ModelError::UnknownRow(row(7)),
    );
    refused(&mut doc, Op::MoveRow { table: t, row: row(0), index: 2 }, ModelError::BadIndex);
    let not_table = Op::InsertRow { table: PARA, index: 0, row: row(7) };
    refused(&mut doc, not_table, ModelError::NotTable(PARA));
    let missing = Op::InsertRow { table: BlockId(99), index: 0, row: row(7) };
    refused(&mut doc, missing, ModelError::UnknownBlock(BlockId(99)));
}

#[test]
fn columns_are_inserted_moved_set_and_removed_with_their_cells() {
    let mut doc = doc_with(2, 3);
    let column = Column::new(col(9)).width(12.5).align(Align::Right);
    doc.apply(&Op::InsertColumn { table: TABLE, index: 3, column }).unwrap();
    assert_eq!(table(&doc).column(col(9)), Some(&column));
    doc.apply(&Op::MoveColumn { table: TABLE, column: col(9), index: 0 }).unwrap();
    assert_eq!(table(&doc).column_index(col(9)), Some(0));
    let set = ColumnSetting::Width(Some(2.0));
    doc.apply(&Op::SetColumn { table: TABLE, column: col(9), set }).unwrap();
    let set = ColumnSetting::Align(None);
    doc.apply(&Op::SetColumn { table: TABLE, column: col(9), set }).unwrap();
    assert_eq!(table(&doc).column(col(9)), Some(&Column::new(col(9)).width(2.0)));
    doc.apply(&Op::RemoveColumn { table: TABLE, column: col(1) }).unwrap();
    assert_eq!(table(&doc).cell(key(0, 1)), None);
    assert_eq!(text(&doc, key(0, 2)), "0.2");
    assert_eq!((table(&doc).filled(), doc.filled_cells()), (4, 4));
}

#[test]
fn column_edits_that_do_not_fit_are_refused_whole() {
    let mut doc = doc_with(2, 2);
    let t = TABLE;
    let again = Op::InsertColumn { table: t, index: 0, column: Column::new(col(0)) };
    refused(&mut doc, again, ModelError::DuplicateColumn(col(0)));
    let past = Op::InsertColumn { table: t, index: 3, column: Column::new(col(7)) };
    refused(&mut doc, past, ModelError::BadIndex);
    for width in [1.9, 60.5, f64::NAN, f64::INFINITY, -3.0] {
        let column = Column::new(col(7)).width(width);
        let op = Op::InsertColumn { table: t, index: 0, column };
        refused(&mut doc, op, ModelError::Unfit("column width".into()));
        let set = ColumnSetting::Width(Some(width));
        let op = Op::SetColumn { table: t, column: col(0), set };
        refused(&mut doc, op, ModelError::Unfit("column width".into()));
    }
    let gone = ModelError::UnknownColumn(col(7));
    refused(&mut doc, Op::RemoveColumn { table: t, column: col(7) }, gone.clone());
    refused(&mut doc, Op::MoveColumn { table: t, column: col(7), index: 0 }, gone.clone());
    let set = ColumnSetting::Align(Some(Align::Center));
    refused(&mut doc, Op::SetColumn { table: t, column: col(7), set }, gone);
    refused(&mut doc, Op::MoveColumn { table: t, column: col(0), index: 2 }, ModelError::BadIndex);
}

#[test]
fn a_table_is_not_turned_into_another_type_here_nor_another_into_a_table() {
    let mut doc = doc_with(1, 1);
    let to_para = Op::SetKind { id: TABLE, kind: BlockKind::new(kinds::PARAGRAPH) };
    refused(&mut doc, to_para.clone(), ModelError::TableKind(TABLE));
    let to_table = Op::SetKind { id: PARA, kind: BlockKind::new("table") };
    refused(&mut doc, to_table.clone(), ModelError::TableKind(PARA));
    // From elsewhere the type changes; a block made a table that has
    // no rows or columns is an empty table.
    doc.adopt(&to_table).unwrap();
    assert!(doc.get(PARA).unwrap().content.table().unwrap().rows().is_empty());
    doc.adopt(&to_para).unwrap();
    assert!(doc.get(TABLE).unwrap().content.table().is_none());
    assert_eq!(doc.filled_cells(), 0);
}

#[test]
fn the_reserved_table_property_is_not_written_here() {
    let mut doc = doc_with(1, 1);
    let op = Op::SetProp { id: TABLE, key: "$table".into(), value: Some(PropValue::Int(1)) };
    refused(&mut doc, op, ModelError::Unfit("$table".into()));
}

#[test]
fn a_table_written_by_a_newer_version_is_not_edited() {
    let mut doc = Document::new(registry());
    let block = BlockDraft::new(TABLE, "table").table(draft(1, 1)).prop("$version", 2);
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
    refused(
        &mut doc,
        Op::InsertRow { table: TABLE, index: 0, row: row(5) },
        ModelError::Newer(TABLE),
    );
    refused(&mut doc, write(TABLE, key(0, 0), 0..0, "x"), ModelError::Newer(TABLE));
    doc.apply(&Op::RemoveBlock { id: TABLE }).unwrap();
    assert_eq!(doc.filled_cells(), 0);
}

#[test]
fn insert_ops_rebuild_the_table_with_the_same_ids() {
    let mut doc = doc_with(2, 2);
    let set = ColumnSetting::Width(Some(8.0));
    doc.apply(&Op::SetColumn { table: TABLE, column: col(1), set }).unwrap();
    let mut copy = Document::new(registry());
    for op in doc.insert_ops() {
        copy.apply(&op).unwrap();
    }
    assert_eq!(copy.get(TABLE), doc.get(TABLE));
    assert_eq!(copy.filled_cells(), 4);
    let order: Vec<CellKey> = table(&doc).filled_cells().iter().map(|(key, _)| *key).collect();
    assert_eq!(order, vec![key(0, 0), key(0, 1), key(1, 0), key(1, 1)]);
}

#[test]
fn table_operations_name_their_table_and_list_changes_are_recorded() {
    let ops = [
        Op::InsertRow { table: TABLE, index: 0, row: row(5) },
        Op::MoveColumn { table: TABLE, column: col(0), index: 0 },
        write(TABLE, key(0, 0), 0..0, "x"),
        Op::SetColumn { table: TABLE, column: col(0), set: ColumnSetting::Align(None) },
    ];
    for op in &ops {
        assert_eq!(op.target(), TABLE);
        assert!(op.is_table_edit());
    }
    assert_eq!(ops[2].cell(), Some(key(0, 0)));
    assert!(!Op::RemoveBlock { id: TABLE }.is_table_edit());
    let mut one = Changes::default();
    for op in &ops {
        one.record(op);
    }
    let mut all = Changes::default();
    all.record_all(&ops);
    assert_eq!(one, all);
    assert_eq!((one.changed.clone(), one.rows.clone()), (vec![TABLE], vec![TABLE]));
    let mut cells = Changes::default();
    cells.record(&ops[2]);
    assert!(cells.rows.is_empty() && !cells.is_empty());
}
