// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A table as plain text: one line per row, cells joined by tabs.

use editor_formats::to_plain_text;
use editor_model::*;

use crate::support::*;

#[test]
fn a_table_is_one_line_per_row_with_cells_joined_by_tabs() {
    let doc = grid_doc(&[&["Name", "", "Total"], &["two\nlines", "a\tb", "12"]], columns(3), &[]);
    assert_eq!(to_plain_text(&doc), "Name\t\tTotal\ntwo lines\ta b\t12\n");
}

#[test]
fn a_table_under_a_list_item_is_indented_and_atoms_are_dropped() {
    let mut doc = Document::new(tables());
    let item = BlockDraft::new(BlockId(1), kinds::BULLETED).text(InlineText::plain("item"));
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block: item }).unwrap();
    let atom = Atom { kind: "mention".into(), attrs: Default::default() };
    let mut text = InlineText::plain("a ");
    text.append(&InlineText::atom(atom, Marks::default()));
    let draft = TableDraft::new(vec![RowId(1)], vec![Column::new(ColumnId(1))])
        .cell(CellKey::new(RowId(1), ColumnId(1)), text);
    let block = BlockDraft::new(TABLE, "table").table(draft);
    doc.apply(&Op::InsertBlock { parent: Some(BlockId(1)), index: 0, block }).unwrap();
    assert_eq!(to_plain_text(&doc), "item\n  a \n");
}

#[test]
fn a_table_with_no_column_writes_nothing() {
    let doc = grid_doc(&[&[], &[]], Vec::new(), &[]);
    assert_eq!(to_plain_text(&doc), "");
}
