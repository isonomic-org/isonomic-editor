// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A registry that holds a `table` type, one that does not, and tables
//! to write and read.

#![allow(dead_code)]

use std::sync::Arc;

use editor_formats::{FormatError, from_json, to_json_string};
use editor_model::*;
use serde_json::Value;

/// The IDs of the example in B40.
pub const TABLE: BlockId = BlockId(0xa_0000_0000_0000_0007);
pub const NAME: ColumnId = ColumnId(0xa_0000_0000_0000_0008);
pub const TOTAL: ColumnId = ColumnId(0xa_0000_0000_0000_0009);
pub const HEAD: RowId = RowId(0xa_0000_0000_0000_000a);
pub const BODY: RowId = RowId(0xa_0000_0000_0000_000b);

fn base() -> Registry {
    let mut registry = Registry::new();
    registry
        .register(BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any))
        .unwrap();
    registry
}

/// A registry with a `table` type, as the standard set will have.
pub fn tables() -> Arc<Registry> {
    let mut registry = base();
    let table = BlockSchema::new("table", ContentKind::Table, ChildPolicy::None)
        .prop(PropDef::new("header_row", PropType::Bool, PropValue::Bool(true)))
        .prop(PropDef::new("header_column", PropType::Bool, PropValue::Bool(false)));
    registry.register(table).unwrap();
    Arc::new(registry)
}

/// A registry that knows no tables.
pub fn plain() -> Arc<Registry> {
    Arc::new(base())
}

pub fn read_in(text: &str, registry: Arc<Registry>, limits: Limits) -> Document {
    from_json(text, registry, limits).expect("reads")
}

pub fn read(text: &str) -> Document {
    read_in(text, tables(), Limits::default())
}

pub fn try_read(text: &str) -> Result<Document, FormatError> {
    from_json(text, tables(), Limits::default())
}

pub fn wrap(blocks: &str) -> String {
    format!(r#"{{"format":"isonomic.doc/1","blocks":[{blocks}]}}"#)
}

/// A `table` block with the ID of B40 and `$table` as given.
pub fn table_with(raw: &str) -> String {
    wrap(&format!(
        r#"{{"id":"{TABLE}","type":"table","props":{{"$table":{raw}}},"tunes":{{}},"content":null,"children":[]}}"#
    ))
}

pub fn hex(id: u128) -> String {
    format!("{id:032x}")
}

pub fn table(doc: &Document, id: BlockId) -> &Table {
    doc.get(id).and_then(|block| block.content.table()).expect("a table")
}

pub fn cell_text(table: &Table, row: RowId, column: ColumnId) -> &str {
    table.cell(CellKey::new(row, column)).map_or("", InlineText::text)
}

pub fn block_json(doc: &Document, id: BlockId) -> Value {
    let block = doc.get(id).expect("the block");
    editor_formats::block_to_json(doc, block)
}

/// The table of the example in B40.
pub fn example() -> Document {
    let mut doc = Document::new(tables());
    let draft = TableDraft::new(
        vec![HEAD, BODY],
        vec![Column::new(NAME), Column::new(TOTAL).width(12.5).align(Align::Right)],
    )
    .cell(CellKey::new(HEAD, NAME), InlineText::plain("Name"))
    .cell(CellKey::new(HEAD, TOTAL), InlineText::plain("Total"));
    let block = BlockDraft::new(TABLE, "table").prop("header_row", true).table(draft);
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
    doc
}

/// The document reads back as it is, and its JSON is written again
/// byte for byte.
pub fn sound(doc: &Document) {
    let text = to_json_string(doc);
    let back = from_json(&text, doc.registry().clone(), doc.limits().clone()).unwrap();
    assert_eq!(back.flat(), doc.flat());
    for id in doc.flat() {
        assert_eq!(back.get(id), doc.get(id));
        assert!(!back.get(id).unwrap().props.contains_key(TABLE_KEY) || !is_table(&back, id));
    }
    assert_eq!(to_json_string(&back), text);
}

fn is_table(doc: &Document, id: BlockId) -> bool {
    doc.registry().content(&doc.get(id).unwrap().kind) == ContentKind::Table
}

/// A document with one table of these rows and columns, cells given by
/// row and column number, under the B40 example's block ID.
pub fn grid_doc(rows: &[&[&str]], columns: Vec<Column>, props: &[(&str, PropValue)]) -> Document {
    let mut doc = Document::new(tables());
    let ids: Vec<RowId> = (0..rows.len()).map(|r| RowId(100 + r as u128)).collect();
    let column_ids: Vec<ColumnId> = columns.iter().map(|column| column.id).collect();
    let mut draft = TableDraft::new(ids.clone(), columns);
    for (row, cells) in ids.iter().zip(rows) {
        for (column, text) in column_ids.iter().zip(cells.iter()) {
            if !text.is_empty() {
                draft = draft.cell(CellKey::new(*row, *column), InlineText::plain(text));
            }
        }
    }
    let mut block = BlockDraft::new(TABLE, "table").table(draft);
    for (key, value) in props {
        block = block.prop(key, value.clone());
    }
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
    doc
}

pub fn columns(n: u128) -> Vec<Column> {
    (0..n).map(|c| Column::new(ColumnId(200 + c))).collect()
}

/// The only table of a document, wherever it is.
pub fn only_table(doc: &Document) -> &Table {
    let mut found = doc.flat().into_iter().filter_map(|id| doc.get(id)?.content.table());
    let table = found.next().expect("a table");
    assert!(found.next().is_none(), "one table");
    table
}

/// A table's cell texts, row by row.
pub fn texts(table: &Table) -> Vec<Vec<String>> {
    table
        .rows()
        .iter()
        .map(|row| {
            let cells = table.columns().iter();
            cells.map(|column| cell_text(table, *row, column.id).to_owned()).collect()
        })
        .collect()
}

pub fn from_md(text: &str) -> Document {
    editor_formats::from_markdown(text, tables(), &mut SeqIds::new(1))
}
