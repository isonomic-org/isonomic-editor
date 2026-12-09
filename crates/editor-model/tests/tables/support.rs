// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A registry that holds a `table` type, and tables to edit.

#![allow(dead_code)]

use std::sync::Arc;

use editor_model::*;

pub const TABLE: BlockId = BlockId(10);
pub const PARA: BlockId = BlockId(20);

pub fn registry() -> Arc<Registry> {
    let mut registry = Registry::new();
    registry
        .register(BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any))
        .unwrap();
    registry.register(BlockSchema::new("table", ContentKind::Table, ChildPolicy::None)).unwrap();
    Arc::new(registry)
}

pub fn row(n: u128) -> RowId {
    RowId(100 + n)
}

pub fn col(n: u128) -> ColumnId {
    ColumnId(200 + n)
}

pub fn key(r: u128, c: u128) -> CellKey {
    CellKey::new(row(r), col(c))
}

/// A draft of `rows` by `columns`, every cell filled with its place.
pub fn draft(rows: u128, columns: u128) -> TableDraft {
    let mut draft = TableDraft::new(
        (0..rows).map(row).collect(),
        (0..columns).map(|c| Column::new(col(c))).collect(),
    );
    for r in 0..rows {
        for c in 0..columns {
            draft = draft.cell(key(r, c), InlineText::plain(&format!("{r}.{c}")));
        }
    }
    draft
}

pub fn insert_table(doc: &mut Document, draft: TableDraft) -> Result<(), ModelError> {
    let block = BlockDraft::new(TABLE, "table").table(draft);
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block })
}

/// A document with a paragraph and, before it, a table of `rows` by
/// `columns` with every cell filled.
pub fn doc_with(rows: u128, columns: u128) -> Document {
    doc_limited(rows, columns, Limits::default())
}

pub fn doc_limited(rows: u128, columns: u128, limits: Limits) -> Document {
    let mut doc = Document::with_limits(registry(), limits);
    let para = BlockDraft::new(PARA, kinds::PARAGRAPH).text(InlineText::plain("after"));
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block: para }).unwrap();
    insert_table(&mut doc, draft(rows, columns)).unwrap();
    doc
}

pub fn table(doc: &Document) -> &Table {
    doc.get(TABLE).and_then(|block| block.content.table()).expect("a table")
}

pub fn text(doc: &Document, key: CellKey) -> &str {
    table(doc).cell(key).map_or("", InlineText::text)
}

pub fn write(table: BlockId, cell: CellKey, range: std::ops::Range<usize>, with: &str) -> Op {
    Op::ReplaceCellText { table, cell, range, with: InlineText::plain(with) }
}

/// Applies `op`, expects `error`, and checks the document is as it was.
#[track_caller]
pub fn refused(doc: &mut Document, op: Op, error: ModelError) {
    let before = doc.clone();
    assert_eq!(doc.apply(&op), Err(error), "{op:?}");
    assert_eq!(doc.get(TABLE), before.get(TABLE));
    assert_eq!(doc.flat(), before.flat());
    assert_eq!(doc.filled_cells(), before.filled_cells());
}
