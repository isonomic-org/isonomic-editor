// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Copy and paste of cells (B41). Selected cells copy as a table of
//! their own. A paste with the caret or a selection in a table goes in
//! cell by cell when it is one table or text holding a tab, as text in
//! one cell when it is one text block, and as the text of its blocks
//! joined by line breaks otherwise: a cell holds text, never blocks.
//! A paste that would pass a limit is refused whole.

use std::collections::HashSet;

use editor_model::{
    BlockDraft, BlockId, CellKey, Column, ColumnId, Document, IdSource, InlineText, Intent, Op,
    RowId, Selection, Table, TableDraft, Transaction,
};

use crate::build::{Builder, past_grapheme};
use crate::cell::{cell_at, cell_replace_op, cell_text, cells_at, table_of};

/// The two switches of a table that a copy of some of its cells keeps
/// only when it holds the first row or the first column.
const HEADER_ROW: &str = "header_row";
const HEADER_COLUMN: &str = "header_column";

/// Rows of cells' texts, as a paste puts them into a table: the first
/// row from the caret's cell, right and down.
pub type Grid = Vec<Vec<InlineText>>;

/// Selected cells as a table of their own: the selected rows and
/// columns in table order, with their cells, column settings and IDs.
/// The header row and column are kept only when the first row or the
/// first column is among them.
pub(crate) fn copy_cells(doc: &Document, selection: &Selection) -> Option<Document> {
    let Selection::Cells { table: id, rows, columns } = selection else { return None };
    let (block, table) = (doc.get(*id)?, table_of(doc, *id)?);
    let (rows, columns): (HashSet<_>, HashSet<_>) =
        (rows.iter().collect(), columns.iter().collect());
    let rows: Vec<RowId> = table.rows().iter().copied().filter(|r| rows.contains(r)).collect();
    let columns: Vec<Column> =
        table.columns().iter().filter(|c| columns.contains(&c.id)).cloned().collect();
    if rows.is_empty() || columns.is_empty() {
        return None;
    }
    let mut draft = TableDraft::new(rows.clone(), columns.clone());
    for row in &rows {
        for column in &columns {
            let key = CellKey::new(*row, column.id);
            if let Some(text) = table.cell(key) {
                draft = draft.cell(key, text.clone());
            }
        }
    }
    let mut props = block.props.clone();
    if table.rows().first() != rows.first() {
        props.remove(HEADER_ROW);
    }
    if table.columns().first().map(|c| c.id) != columns.first().map(|c| c.id) {
        props.remove(HEADER_COLUMN);
    }
    let copy = BlockDraft::of_kind(*id, block.kind.clone())
        .props(props)
        .tunes(block.tunes.clone())
        .table(draft);
    let mut out = Document::with_limits(doc.registry().clone(), doc.limits().clone());
    out.apply(&Op::InsertBlock { parent: None, index: 0, block: copy }).ok()?;
    Some(out)
}

/// Text holding a tab as a grid: lines are rows, tabs split cells.
/// `None` for text with no tab, which is not a grid.
pub fn tab_grid(text: &str) -> Option<Grid> {
    if !text.contains('\t') {
        return None;
    }
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let text = text.strip_suffix('\n').unwrap_or(&text);
    Some(text.split('\n').map(|line| line.split('\t').map(InlineText::plain).collect()).collect())
}

/// A table's cells as a grid, in row and column order.
fn table_grid(table: &Table) -> Grid {
    let row = |row: &RowId| {
        let cell = |column: &Column| table.cell(CellKey::new(*row, column.id)).cloned();
        table.columns().iter().map(|column| cell(column).unwrap_or_default()).collect()
    };
    table.rows().iter().map(row).collect()
}

/// A table as lines of text, one per row, its cells joined by tabs.
pub(crate) fn table_lines(table: &Table) -> Vec<InlineText> {
    let tab = InlineText::plain("\t");
    let line = |cells: Vec<InlineText>| {
        let mut out = InlineText::new();
        for (at, cell) in cells.iter().enumerate() {
            if at > 0 {
                out.append(&tab);
            }
            out.append(cell);
        }
        out
    };
    table_grid(table).into_iter().map(line).collect()
}

/// The cell a paste starts from: the caret's, or the top-left selected
/// cell, when it takes edits.
fn paste_origin(doc: &Document, selection: &Selection) -> Option<(BlockId, CellKey)> {
    if let Some(at) = cell_at(doc, selection) {
        return Some((at.table, at.cell));
    }
    let cells = cells_at(doc, selection)?;
    Some((cells.table, *cells.cells.first()?))
}

/// Pastes `grid` into a table, cell by cell from the caret's cell or the
/// top-left selected cell, right and down, replacing those cells' text.
/// Rows and columns are added at the end, with fresh IDs, where the grid
/// reaches past the table. The selection ends on the cells pasted into.
/// `None`, and nothing changes, when the selection is not in a table or
/// the paste would pass a limit.
pub fn table_paste_grid(
    doc: &Document,
    selection: &Selection,
    grid: &[Vec<InlineText>],
    ids: &mut dyn IdSource,
) -> Option<Transaction> {
    let bytes: usize = grid.iter().flatten().map(InlineText::len).sum();
    if bytes > doc.limits().paste_bytes {
        return None;
    }
    let (id, origin) = paste_origin(doc, selection)?;
    let table = table_of(doc, id)?;
    let (height, width) = (grid.len(), grid.iter().map(Vec::len).max()?);
    if height == 0 || width == 0 {
        return None;
    }
    let (top, left) = (table.row_index(origin.row)?, table.column_index(origin.column)?);
    let mut rows: Vec<RowId> = table.rows()[top..].iter().take(height).copied().collect();
    let mut columns: Vec<ColumnId> =
        table.columns()[left..].iter().take(width).map(|c| c.id).collect();
    let mut build = Builder::new(doc);
    let limits = doc.limits();
    if table.rows().len() + height - rows.len() > limits.table_rows
        || table.columns().len() + width - columns.len() > limits.table_columns
    {
        return None;
    }
    while rows.len() < height {
        let (row, index) = (ids.next_row(), table_of(&build.doc, id)?.rows().len());
        build.push(Op::InsertRow { table: id, index, row })?;
        rows.push(row);
    }
    while columns.len() < width {
        let (column, index) = (ids.next_column(), table_of(&build.doc, id)?.columns().len());
        build.push(Op::InsertColumn { table: id, index, column: Column::new(column) })?;
        columns.push(column);
    }
    for (line, row) in grid.iter().zip(&rows) {
        for (at, column) in columns.iter().enumerate() {
            let cell = CellKey::new(*row, *column);
            let with = line.get(at).cloned().unwrap_or_default();
            let now = table_of(&build.doc, id)?;
            if now.held_back(cell) {
                return None;
            }
            let old = now.cell(cell);
            if old == Some(&with) || (old.is_none() && with.is_empty()) {
                continue;
            }
            let range = 0..old.map_or(0, InlineText::len);
            build.push(Op::ReplaceCellText { table: id, cell, range, with })?;
        }
    }
    let pasted = Selection::Cells { table: id, rows, columns };
    Some(Transaction { ops: build.ops, selection: Some(pasted), intent: Intent::Paste })
}

/// Pastes text into one cell: at the caret, in place of the selected
/// text, or with cells selected in place of the anchor cell's text. The
/// caret ends after it.
fn paste_text(doc: &Document, selection: &Selection, with: InlineText) -> Option<Transaction> {
    if with.len() > doc.limits().paste_bytes || with.is_empty() {
        return None;
    }
    let (id, cell, range) = match cell_at(doc, selection) {
        Some(at) => (at.table, at.cell, at.range()),
        None => {
            let cells = cells_at(doc, selection)?;
            let table = table_of(doc, cells.table)?;
            if table.held_back(cells.anchor) {
                return None;
            }
            (cells.table, cells.anchor, 0..cell_text(table, cells.anchor).len())
        }
    };
    let op = cell_replace_op(table_of(doc, id)?, id, cell, range.clone(), with.clone())?;
    let mut build = Builder::new(doc);
    build.push(op)?;
    let text = cell_text(table_of(&build.doc, id)?, cell);
    let caret = past_grapheme(text, (range.start + with.len()).min(text.len()));
    let caret = Selection::cell_caret(id, cell, caret);
    Some(Transaction { ops: build.ops, selection: Some(caret), intent: Intent::Paste })
}

/// Pastes a fragment with the caret or a selection in a table (B41):
/// one table, and nothing else, goes in cell by cell; one text block as
/// text in the cell; anything else as the text of its blocks, in
/// document order, joined by line breaks, a table's rows as lines with
/// its cells joined by tabs. `None`, and nothing changes, when the
/// selection is not in a table, there is no text to paste, or the paste
/// would pass a limit.
pub fn table_paste(
    doc: &Document,
    selection: &Selection,
    fragment: &Document,
    ids: &mut dyn IdSource,
) -> Option<Transaction> {
    let single = match fragment.root() {
        [only] => fragment.get(*only).filter(|block| block.children.is_empty()),
        _ => None,
    };
    if let Some(table) = single.and_then(|block| block.content.table()) {
        return table_paste_grid(doc, selection, &table_grid(table), ids);
    }
    if let Some(block) = single.filter(|block| fragment.registry().edits_text(block)) {
        return paste_text(doc, selection, block.content.to_inline());
    }
    let mut lines: Vec<InlineText> = Vec::new();
    for id in fragment.flat() {
        let Some(block) = fragment.get(id) else { continue };
        match block.content.table() {
            Some(table) => lines.extend(table_lines(table)),
            None if block.content.has_text() => lines.push(block.content.to_inline()),
            None => {}
        }
    }
    let mut text = InlineText::new();
    for (at, line) in lines.iter().enumerate() {
        if at > 0 {
            text.append(&InlineText::plain("\n"));
        }
        text.append(line);
    }
    paste_text(doc, selection, text)
}

/// Pastes text as written into a cell, for paste as plain text: no
/// Markdown is read and no grid is made. Line ends are made `\n`.
pub fn table_paste_plain(doc: &Document, selection: &Selection, text: &str) -> Option<Transaction> {
    if text.len() > doc.limits().paste_bytes {
        return None;
    }
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    paste_text(doc, selection, InlineText::plain(&text))
}
