// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A registry that holds a `table` type, a document with a table
//! between two paragraphs, and helpers to run and check commands.

#![allow(dead_code)]

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use editor_commands::{BlockCommand, CommandCx, table_commands};
use editor_model::*;

pub const TABLE: BlockId = BlockId(10);
pub const BEFORE: BlockId = BlockId(1);
pub const AFTER: BlockId = BlockId(2);

pub fn registry() -> Arc<Registry> {
    let mut registry = Registry::new();
    for kind in [kinds::PARAGRAPH, kinds::HEADING] {
        registry.register(BlockSchema::new(kind, ContentKind::Inline, ChildPolicy::Any)).unwrap();
    }
    registry
        .register(BlockSchema::new(kinds::DIVIDER, ContentKind::None, ChildPolicy::None))
        .unwrap();
    let table = BlockSchema::new("table", ContentKind::Table, ChildPolicy::None)
        .prop(PropDef::new("header_row", PropType::Bool, PropValue::Bool(true)))
        .prop(PropDef::new("header_column", PropType::Bool, PropValue::Bool(false)));
    registry.register(table).unwrap();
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

/// A table of `rows` by `columns`, each cell holding its place, "r.c".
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

/// "before", a table, "after".
pub fn doc_of(draft: TableDraft) -> Document {
    doc_with_limits(draft, Limits::default())
}

pub fn doc_with_limits(draft: TableDraft, limits: Limits) -> Document {
    let mut doc = Document::with_limits(registry(), limits);
    let blocks = [
        BlockDraft::new(BEFORE, kinds::PARAGRAPH).text(InlineText::plain("before")),
        BlockDraft::new(TABLE, "table").table(draft),
        BlockDraft::new(AFTER, kinds::PARAGRAPH).text(InlineText::plain("after")),
    ];
    for (index, block) in blocks.into_iter().enumerate() {
        doc.apply(&Op::InsertBlock { parent: None, index, block }).unwrap();
    }
    doc
}

/// A 3 by 3 table between two paragraphs.
pub fn doc() -> Document {
    doc_of(draft(3, 3))
}

pub fn table(doc: &Document) -> &Table {
    doc.get(TABLE).and_then(|block| block.content.table()).expect("a table")
}

pub fn text(doc: &Document, cell: CellKey) -> &str {
    table(doc).cell(cell).map_or("", InlineText::text)
}

pub fn caret(cell: CellKey, offset: usize) -> Selection {
    Selection::cell_caret(TABLE, cell, offset)
}

pub fn cells(rows: &[u128], columns: &[u128]) -> Selection {
    Selection::Cells {
        table: TABLE,
        rows: rows.iter().map(|r| row(*r)).collect(),
        columns: columns.iter().map(|c| col(*c)).collect(),
    }
}

/// Applies every operation of `tx`, which must all be accepted.
#[track_caller]
pub fn apply(doc: &mut Document, tx: &Transaction) {
    for op in &tx.ops {
        doc.apply(op).unwrap_or_else(|error| panic!("{op:?}: {error}"));
    }
}

/// The document after `tx`.
#[track_caller]
pub fn after(doc: &Document, tx: &Transaction) -> Document {
    let mut out = doc.clone();
    apply(&mut out, tx);
    out
}

/// IDs for the tests: replica 9.
pub fn ids() -> SeqIds {
    SeqIds::new(9)
}

/// A row ID written as a command takes it.
pub fn hex(id: u128) -> PropValue {
    PropValue::Text(format!("{id:032x}"))
}

pub fn args(pairs: &[(&str, PropValue)]) -> PropValue {
    let map: BTreeMap<String, PropValue> =
        pairs.iter().map(|(key, value)| (key.to_string(), value.clone())).collect();
    PropValue::Map(map)
}

pub fn list(ids: &[u128]) -> PropValue {
    PropValue::List(ids.iter().map(|id| hex(*id)).collect())
}

pub fn command(name: &str) -> Arc<dyn BlockCommand> {
    table_commands().into_iter().find(|command| command.name() == name).expect("a command")
}

/// Runs table command `name` on the table, with `selection` and `args`,
/// and returns the transaction its edit is.
pub fn run(
    doc: &Document,
    selection: &Selection,
    name: &str,
    args: PropValue,
) -> Option<Transaction> {
    run_on(doc, selection, Some(TABLE), name, args)
}

pub fn run_on(
    doc: &Document,
    selection: &Selection,
    target: Option<BlockId>,
    name: &str,
    args: PropValue,
) -> Option<Transaction> {
    let mut ids = ids();
    let mut cx = CommandCx::new(doc, selection, target, &mut ids);
    let edit = command(name).run(&mut cx, &args)?;
    Some(edit.into_transaction(Intent::Command))
}

/// What is wrong with the document's tables, and with `selection` as a
/// selection of it: empty when all is well.
pub fn problems(doc: &Document, selection: Option<&Selection>) -> Vec<String> {
    let mut out = Vec::new();
    let mut filled = 0;
    for id in doc.flat() {
        let Some(table) = doc.get(id).and_then(|block| block.content.table()) else { continue };
        filled += table.filled();
        let rows: HashSet<_> = table.rows().iter().collect();
        let columns: HashSet<_> = table.columns().iter().map(|column| column.id).collect();
        if rows.len() != table.rows().len() || columns.len() != table.columns().len() {
            out.push(format!("{id}: a row or column listed twice"));
        }
        if table.columns().iter().any(|column| !column.fits()) {
            out.push(format!("{id}: a column setting out of range"));
        }
        for (cell, text) in table.filled_cells() {
            if !rows.contains(&cell.row) || !columns.contains(&cell.column) || text.is_empty() {
                out.push(format!("{id}: cell {cell:?} should not be held"));
            }
            let total: usize = text.runs().iter().map(|run| run.len).sum();
            if total != text.len() || text.len() > doc.limits().cell_text_bytes {
                out.push(format!("{id}: cell {cell:?} has bad runs or is too long"));
            }
        }
        if table.rows().is_empty() || table.columns().is_empty() {
            out.push(format!("{id}: an empty table, which no command makes"));
        }
        if table.rows().len() > doc.limits().table_rows
            || table.columns().len() > doc.limits().table_columns
            || table.filled() > doc.limits().table_cells
        {
            out.push(format!("{id}: past a limit"));
        }
    }
    if filled != doc.filled_cells() {
        out.push(format!("{filled} cells filled, the document counts {}", doc.filled_cells()));
    }
    if doc.flat().len() != doc.len() {
        out.push("the tree and the block count disagree".into());
    }
    if let Some(selection) = selection
        && !selection_fits(doc, selection)
    {
        out.push(format!("the selection {selection:?} is not in the document"));
    }
    out
}

/// Whether a selection names what is there, on boundaries: grapheme
/// boundaries in a cell, character boundaries in a block's text (where
/// typing can leave the caret inside a grapheme).
pub fn selection_fits(doc: &Document, selection: &Selection) -> bool {
    match selection {
        Selection::Text { anchor, head } => [anchor, head].iter().all(|at| {
            doc.get(at.block).is_some_and(|block| block.content.text().is_char_boundary(at.offset))
        }),
        Selection::Blocks(blocks) => blocks.iter().all(|id| doc.contains(*id)),
        Selection::Cells { table, rows, columns } => {
            let Some(found) = doc.get(*table).and_then(|block| block.content.table()) else {
                return false;
            };
            !rows.is_empty()
                && !columns.is_empty()
                && rows.iter().all(|row| found.has_row(*row))
                && columns.iter().all(|column| found.column(*column).is_some())
        }
        Selection::CellText { table, cell, anchor, head, .. } => {
            let Some(found) = doc.get(*table).and_then(|block| block.content.table()) else {
                return false;
            };
            let text = found.cell(*cell).map_or("", InlineText::text);
            found.has_cell(*cell)
                && [anchor, head]
                    .iter()
                    .all(|at| **at <= text.len() && is_grapheme_boundary(text, **at))
        }
        _ => false,
    }
}
