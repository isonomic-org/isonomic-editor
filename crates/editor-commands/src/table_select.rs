// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Selections in a table: the rectangle of cells between an anchor
//! cell and a head cell, a cell's neighbours, and where a selection
//! goes when its rows or columns go away (B37).
//!
//! A selection here is held in model terms: a cell's key and offsets
//! in its text. The view holds a cell's text selection by cell anchors
//! of the store, which follow remote edits and row moves on their own;
//! [`keep_selection`] is what applies when the rows or columns those
//! anchors name are gone.

use editor_model::{
    BlockId, CellKey, ColumnId, Document, Position, RowId, Selection, Table, is_grapheme_boundary,
    prev_grapheme,
};

use crate::cell::{cell_text, table_of};

/// A way out of a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Toward {
    Left,
    Right,
    Up,
    Down,
}

/// The cell next to `cell` toward `toward`, in its row or its column;
/// `None` at the table's edge.
pub(crate) fn neighbour(table: &Table, cell: CellKey, toward: Toward) -> Option<CellKey> {
    let row = table.row_index(cell.row)?;
    let column = table.column_index(cell.column)?;
    let (row, column) = match toward {
        Toward::Left => (row, column.checked_sub(1)?),
        Toward::Right => (row, column + 1),
        Toward::Up => (row.checked_sub(1)?, column),
        Toward::Down => (row + 1, column),
    };
    Some(CellKey::new(*table.rows().get(row)?, table.columns().get(column)?.id))
}

/// The cell after `cell` in row order, then down; `None` after the
/// last.
pub(crate) fn next_in_order(table: &Table, cell: CellKey) -> Option<CellKey> {
    neighbour(table, cell, Toward::Right).or_else(|| {
        let below = table.rows().get(table.row_index(cell.row)? + 1)?;
        Some(CellKey::new(*below, table.columns().first()?.id))
    })
}

/// The cell before `cell` in row order; `None` before the first.
pub(crate) fn previous_in_order(table: &Table, cell: CellKey) -> Option<CellKey> {
    neighbour(table, cell, Toward::Left).or_else(|| {
        let above = table.rows().get(table.row_index(cell.row)?.checked_sub(1)?)?;
        Some(CellKey::new(*above, table.columns().last()?.id))
    })
}

/// The IDs from `anchor` to `head` of `all`, listed as a `Cells`
/// selection lists them: the anchor's first, the head's last, the
/// others between in table order.
fn span<T: Copy + PartialEq>(all: &[T], anchor: T, head: T) -> Option<Vec<T>> {
    let a = all.iter().position(|at| *at == anchor)?;
    let h = all.iter().position(|at| *at == head)?;
    if a == h {
        return Some(vec![anchor]);
    }
    let middle = all.get(a.min(h) + 1..a.max(h))?.iter().copied();
    Some(std::iter::once(anchor).chain(middle).chain(std::iter::once(head)).collect())
}

/// The cells of the rectangle from `anchor` to `head`.
pub(crate) fn rectangle(
    table: &Table,
    id: BlockId,
    anchor: CellKey,
    head: CellKey,
) -> Option<Selection> {
    let columns: Vec<ColumnId> = table.columns().iter().map(|column| column.id).collect();
    Some(Selection::Cells {
        table: id,
        rows: span(table.rows(), anchor.row, head.row)?,
        columns: span(&columns, anchor.column, head.column)?,
    })
}

/// The ID of `old` nearest to the one at `at` that is still in `new`:
/// the one at `at`, then the next and the one before, then farther.
fn nearest<T: Copy + PartialEq>(old: &[T], at: usize, kept: impl Fn(T) -> bool) -> Option<T> {
    (0..old.len()).find_map(|distance| {
        let after = old.get(at + distance).copied().filter(|id| kept(*id));
        let before = at.checked_sub(distance).and_then(|i| old.get(i)).copied();
        after.or_else(|| before.filter(|id| kept(*id)))
    })
}

/// Where a selection in a table goes once the document has changed
/// from `before` to `after`: a cell's text selection whose cell is
/// gone moves to the start of the nearest cell left, in the same row
/// if it is still there, else the same column; one whose cell is still
/// there keeps its ends, held to the cell's text. Selected cells drop
/// the rows and columns that are gone. A selection left with nothing
/// selects the table as a block; `None` when the table itself is gone.
/// Any other selection is returned as it is.
pub fn keep_selection(
    before: &Document,
    after: &Document,
    selection: &Selection,
) -> Option<Selection> {
    let Some(id) = selection.table() else { return Some(selection.clone()) };
    let table = table_of(after, id).or_else(|| after.get(id)?.content.table())?;
    let as_block = Selection::Blocks(vec![id]);
    if table.rows().is_empty() || table.columns().is_empty() {
        return Some(as_block);
    }
    match selection {
        Selection::CellText { cell, anchor, head, affinity, .. } => {
            if table.has_cell(*cell) {
                let text = cell_text(table, *cell);
                let hold = |at: usize| {
                    let at = at.min(text.len());
                    match is_grapheme_boundary(text, at) {
                        true => at,
                        false => prev_grapheme(text, at),
                    }
                };
                let (anchor, head) = (hold(*anchor), hold(*head));
                let affinity = *affinity;
                return Some(Selection::CellText {
                    table: id,
                    cell: *cell,
                    anchor,
                    head,
                    affinity,
                });
            }
            let old = before.get(id).and_then(|block| block.content.table());
            let row = match table.has_row(cell.row) {
                true => Some(cell.row),
                false => old.and_then(|old| {
                    nearest(old.rows(), old.row_index(cell.row)?, |row| table.has_row(row))
                }),
            };
            let column = match table.column(cell.column) {
                Some(_) => Some(cell.column),
                None => old.and_then(|old| {
                    let columns: Vec<ColumnId> = old.columns().iter().map(|c| c.id).collect();
                    let at = old.column_index(cell.column)?;
                    nearest(&columns, at, |column| table.column(column).is_some())
                }),
            };
            let row = row.unwrap_or(table.rows()[0]);
            let column = column.unwrap_or(table.columns()[0].id);
            Some(Selection::cell_caret(id, CellKey::new(row, column), 0))
        }
        Selection::Cells { rows, columns, .. } => {
            let rows: Vec<RowId> = rows.iter().copied().filter(|row| table.has_row(*row)).collect();
            let columns: Vec<ColumnId> =
                columns.iter().copied().filter(|column| table.column(*column).is_some()).collect();
            if rows.is_empty() || columns.is_empty() {
                return Some(as_block);
            }
            Some(Selection::Cells { table: id, rows, columns })
        }
        _ => Some(selection.clone()),
    }
}

/// The cells from `anchor` to `head` of the table `id`, as a pointer
/// dragged from one cell to another or a Shift-click selects them.
/// `None` when either cell is not in the table.
pub fn cells_between(
    doc: &Document,
    id: BlockId,
    anchor: CellKey,
    head: CellKey,
) -> Option<Selection> {
    let table = table_of(doc, id)?;
    if !table.has_cell(anchor) || !table.has_cell(head) {
        return None;
    }
    rectangle(table, id, anchor, head)
}

/// A text selection from `anchor` extended over the table `table`
/// (B37): it never ends inside the table, so it takes the table whole
/// and ends just past it, at the start of the first block of text
/// after it or at the end of the last one before it, away from
/// `anchor`. With no such block the selection is of blocks, from the
/// anchor's block to the table. `None` when either is not in the
/// document.
pub fn text_over_table(doc: &Document, anchor: Position, table: BlockId) -> Option<Selection> {
    let forward = doc.path(anchor.block)? < doc.path(table)?;
    let mut at = table;
    if forward {
        // Past the table and anything under it.
        at = doc.subtree(table).last().copied().unwrap_or(table);
    }
    loop {
        let next = if forward { doc.next_in_order(at) } else { doc.prev_in_order(at) };
        let Some(next) = next else { break };
        at = next;
        if doc.edits_text(at) {
            let offset = if forward { 0 } else { doc.get(at)?.content.len() };
            let head = Position::new(at, offset);
            return Some(Selection::Text { anchor, head });
        }
    }
    crate::blocks::blocks_between(doc, &doc.flat(), anchor.block, table)
}
