// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The table's commands run by name, each with its refusals: inserting
//! a table, rows and columns, and removing them.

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

#[test]
fn every_command_is_named_once() {
    let names: Vec<String> =
        table_commands().iter().map(|command| command.name().to_owned()).collect();
    assert_eq!(names, TABLE_COMMANDS.map(str::to_owned));
    assert!(names.iter().all(|name| !name.contains('.')), "standard names have no dot");
}

#[test]
fn a_table_goes_after_the_caret_block_with_the_caret_in_its_first_cell() {
    let doc = doc();
    let at = Selection::caret(BEFORE, 2);
    let tx = run_on(&doc, &at, None, "table_insert", PropValue::Null).expect("inserted");
    let doc = after(&doc, &tx);
    let new = doc.root()[1];
    assert_ne!(new, TABLE);
    let block = doc.get(new).unwrap();
    assert!(block.kind.is("table"));
    let inserted = block.content.table().unwrap();
    assert_eq!((inserted.rows().len(), inserted.columns().len()), (3, 3));
    assert_eq!(block.props.get("header_row"), None, "a header row is the default");
    let first = CellKey::new(inserted.rows()[0], inserted.columns()[0].id);
    assert_eq!(tx.selection, Some(Selection::cell_caret(new, first, 0)));
}

#[test]
fn a_table_takes_the_place_of_an_empty_paragraph() {
    let mut doc = doc();
    let empty = BlockDraft::new(BlockId(3), kinds::PARAGRAPH);
    doc.apply(&Op::InsertBlock { parent: None, index: 3, block: empty }).unwrap();
    let args = args(&[
        ("rows", PropValue::Int(2)),
        ("columns", PropValue::Int(4)),
        ("header_row", PropValue::Bool(false)),
    ]);
    let tx = run_on(&doc, &Selection::caret(BlockId(3), 0), None, "table_insert", args).unwrap();
    let doc = after(&doc, &tx);
    assert!(!doc.contains(BlockId(3)));
    let new = *doc.root().last().unwrap();
    let block = doc.get(new).unwrap();
    let inserted = block.content.table().unwrap();
    assert_eq!((inserted.rows().len(), inserted.columns().len()), (2, 4));
    assert_eq!(block.props.get("header_row"), Some(&PropValue::Bool(false)));
}

#[test]
fn a_table_insert_is_refused_without_a_table_type_or_past_a_limit() {
    let doc = doc();
    let at = Selection::caret(BEFORE, 0);
    for bad in [
        args(&[("rows", PropValue::Int(0))]),
        args(&[("columns", PropValue::Int(201))]),
        args(&[("rows", PropValue::Text("3".into()))]),
        args(&[("header_row", PropValue::Int(1))]),
        PropValue::List(Vec::new()),
    ] {
        assert_eq!(run_on(&doc, &at, None, "table_insert", bad.clone()), None, "{bad:?}");
    }
    let limits = Limits { table_rows: 2, ..Limits::default() };
    let small = doc_with_limits(draft(1, 1), limits);
    assert_eq!(run_on(&small, &at, None, "table_insert", PropValue::Null), None);
    let mut registry = Registry::new();
    registry
        .register(BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any))
        .unwrap();
    let mut plain = Document::new(std::sync::Arc::new(registry));
    let block = BlockDraft::new(BEFORE, kinds::PARAGRAPH);
    plain.apply(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
    assert_eq!(run_on(&plain, &at, None, "table_insert", PropValue::Null), None);
}

#[test]
fn rows_go_before_or_after_a_row() {
    let doc = doc();
    let at = caret(key(1, 0), 0);
    let tx = run(&doc, &at, "table_insert_rows", PropValue::Null).expect("one row after");
    let one = after(&doc, &tx);
    assert_eq!(rows(&one).len(), 4);
    assert_eq!(rows(&one)[1], row(1));
    assert_eq!(tx.selection, Some(at.clone()), "the caret stays");
    let args = args(&[
        ("at", hex(row(0).0)),
        ("side", PropValue::from("before")),
        ("count", PropValue::Int(2)),
    ]);
    let two = after(&doc, &run(&doc, &at, "table_insert_rows", args).unwrap());
    assert_eq!(rows(&two).len(), 5);
    assert_eq!(rows(&two)[2], row(0));
    let new = rows(&two)[0];
    assert!(table(&two).cell(CellKey::new(new, col(0))).is_none(), "new rows are empty");
}

#[test]
fn rows_are_refused_for_an_unknown_row_a_bad_side_or_past_the_limit() {
    let doc = doc();
    let at = caret(key(0, 0), 0);
    let unknown = args(&[("at", hex(7))]);
    assert_eq!(run(&doc, &at, "table_insert_rows", unknown), None);
    let side = args(&[("side", PropValue::from("above"))]);
    assert_eq!(run(&doc, &at, "table_insert_rows", side), None);
    let short = args(&[("at", PropValue::from("65"))]);
    assert_eq!(run(&doc, &at, "table_insert_rows", short), None, "IDs are 32 hex digits");
    assert_eq!(run(&doc, &Selection::caret(BEFORE, 0), "table_insert_rows", PropValue::Null), None);
    let limits = Limits { table_rows: 4, ..Limits::default() };
    let small = doc_with_limits(draft(3, 3), limits);
    let two = args(&[("count", PropValue::Int(2))]);
    assert_eq!(run(&small, &at, "table_insert_rows", two), None);
    assert!(run(&small, &at, "table_insert_rows", PropValue::Null).is_some());
}

#[test]
fn columns_go_beside_a_column_with_its_alignment() {
    let mut doc = doc();
    let set = ColumnSetting::Align(Some(Align::Right));
    doc.apply(&Op::SetColumn { table: TABLE, column: col(1), set }).unwrap();
    let set = ColumnSetting::Width(Some(10.0));
    doc.apply(&Op::SetColumn { table: TABLE, column: col(1), set }).unwrap();
    let args = args(&[("at", hex(col(1).0)), ("side", PropValue::from("before"))]);
    let tx = run(&doc, &caret(key(0, 0), 0), "table_insert_columns", args).unwrap();
    let doc = after(&doc, &tx);
    let new = table(&doc).columns()[1];
    assert_eq!(columns(&doc)[2], col(1));
    assert_eq!(new.align, Some(Align::Right));
    assert_eq!(new.width, None);
    let limits = Limits { table_columns: 3, ..Limits::default() };
    let full = doc_with_limits(draft(1, 3), limits);
    assert_eq!(run(&full, &caret(key(0, 0), 0), "table_insert_columns", PropValue::Null), None);
}

#[test]
fn removing_rows_moves_the_caret_to_the_nearest_cell() {
    let doc = doc();
    let at = caret(key(1, 2), 2);
    let tx = run(&doc, &at, "table_remove_rows", PropValue::Null).expect("removed");
    let doc = after(&doc, &tx);
    assert_eq!(rows(&doc), vec![row(0), row(2)]);
    assert_eq!(tx.selection, Some(caret(key(2, 2), 0)), "the same column, the next row");
    let tx = run(&doc, &cells(&[0, 2], &[0]), "table_remove_rows", PropValue::Null).unwrap();
    assert!(after(&doc, &tx).get(TABLE).is_none(), "the last rows take the table");
    assert_eq!(tx.selection, Some(Selection::caret(AFTER, 0)));
}

#[test]
fn removing_columns_by_argument() {
    let doc = doc();
    let args = args(&[("columns", list(&[col(2).0, col(0).0]))]);
    let tx = run(&doc, &caret(key(0, 0), 1), "table_remove_columns", args).unwrap();
    let removed = after(&doc, &tx);
    assert_eq!(columns(&removed), vec![col(1)]);
    assert_eq!(tx.selection, Some(caret(key(0, 1), 0)), "the same row, the nearest column");
    assert_eq!(removed.filled_cells(), 3);
    let all = args_of_columns(&[0, 1, 2]);
    let tx = run(&doc, &Selection::Blocks(vec![TABLE]), "table_remove_columns", all).unwrap();
    assert_eq!(tx.ops, vec![Op::RemoveBlock { id: TABLE }]);
}

fn args_of_columns(at: &[u128]) -> PropValue {
    let ids: Vec<u128> = at.iter().map(|c| col(*c).0).collect();
    args(&[("columns", list(&ids))])
}

#[test]
fn removing_is_refused_for_an_unknown_row_or_a_bad_list() {
    let doc = doc();
    let at = caret(key(0, 0), 0);
    let unknown = args(&[("rows", list(&[row(0).0, 77]))]);
    assert_eq!(run(&doc, &at, "table_remove_rows", unknown), None, "whole or not at all");
    let empty = args(&[("rows", PropValue::List(Vec::new()))]);
    assert_eq!(run(&doc, &at, "table_remove_rows", empty), None);
    let not_list = args(&[("columns", hex(col(0).0))]);
    assert_eq!(run(&doc, &at, "table_remove_columns", not_list), None);
}

#[test]
fn a_command_whose_target_is_not_a_table_changes_nothing() {
    let doc = doc();
    let at = caret(key(0, 0), 0);
    for name in TABLE_COMMANDS.iter().filter(|name| **name != "table_insert") {
        assert_eq!(run_on(&doc, &at, Some(BEFORE), name, PropValue::Null), None, "{name}");
        let text = Selection::caret(BEFORE, 0);
        assert_eq!(run_on(&doc, &text, None, name, PropValue::Null), None, "{name}");
    }
}

#[test]
fn a_move_by_anything_but_one_place_is_refused() {
    let doc = doc();
    let at = caret(key(1, 0), 0);
    for by in [i64::MIN, i64::MAX, 0, 2, -2] {
        let args = args(&[("by", PropValue::Int(by))]);
        assert_eq!(run(&doc, &at, "table_move_rows", args.clone()), None, "{by}");
        assert_eq!(run(&doc, &at, "table_move_columns", args), None, "{by}");
    }
}

#[test]
fn an_empty_table_takes_a_first_row_and_a_first_column() {
    let doc = doc_of(TableDraft::new(Vec::new(), Vec::new()));
    let table_selected = Selection::Blocks(vec![TABLE]);
    let tx = run(&doc, &table_selected, "table_insert_rows", PropValue::Null).expect("a row");
    let with_row = after(&doc, &tx);
    assert_eq!(table(&with_row).rows().len(), 1);
    let tx = run(&with_row, &table_selected, "table_insert_columns", PropValue::Null).unwrap();
    let full = after(&with_row, &tx);
    assert_eq!(table(&full).columns().len(), 1);
    assert!(table(&full).columns()[0].align.is_none());
    let two = args(&[("count", PropValue::Int(2)), ("side", PropValue::from("before"))]);
    let tx = run(&doc, &table_selected, "table_insert_columns", two).expect("two columns");
    assert_eq!(table(&after(&doc, &tx)).columns().len(), 2);
    let unknown = args(&[("at", hex(row(0).0))]);
    assert_eq!(run(&doc, &table_selected, "table_insert_rows", unknown), None, "no such row");
    let rows_only = doc_of(TableDraft::new(vec![row(0)], Vec::new()));
    let tx = run(&rows_only, &table_selected, "table_insert_columns", PropValue::Null).unwrap();
    assert_eq!(table(&after(&rows_only, &tx)).columns().len(), 1);
    assert_eq!(
        run(&rows_only, &table_selected, "table_insert_rows", PropValue::Null),
        None,
        "rows are there: one of them is needed"
    );
}
