// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The keys of a table (B37) as pure functions: Tab, Shift-Tab and
//! Enter in a cell, the arrows at a cell's edge, Shift with an arrow,
//! the arrows with cells selected, and the way into a table from the
//! blocks around it. A move that only changes the selection is a
//! transaction with no operations, or a selection; one that adds or
//! removes a row is one transaction, so one undo step.
//!
//! Where a key's place in a cell depends on how its text is laid out
//! (the first or last line, the horizontal place), the view decides
//! and these give the cell: a caret that goes up lands at the end of
//! the cell above, one that goes down at the start of the cell below,
//! and the view moves it to the horizontal place.

use editor_model::{BlockId, CellKey, Document, Intent, Op, Selection, Transaction};

use crate::build::{Builder, content};
use crate::cell::{cell_at, cell_text, cells_at, table_of};
use crate::table_select::{Toward, neighbour, next_in_order, previous_in_order, rectangle};

/// The cell a key acts from: the one with the caret, or the head of
/// selected cells.
fn head_cell(doc: &Document, selection: &Selection) -> Option<(BlockId, CellKey)> {
    if let Some(at) = cell_at(doc, selection) {
        return Some((at.table, at.cell));
    }
    let cells = cells_at(doc, selection)?;
    Some((cells.table, cells.head))
}

fn end_of(doc: &Document, table: BlockId, cell: CellKey) -> Option<Selection> {
    let len = cell_text(table_of(doc, table)?, cell).len();
    Some(Selection::cell_caret(table, cell, len))
}

fn moved(selection: Selection) -> Transaction {
    Transaction::new(Intent::Command).select(selection)
}

/// A row added at the end of the table, with the caret in its cell of
/// `column`.
fn append_row(
    doc: &Document,
    table: BlockId,
    column: editor_model::ColumnId,
    ids: &mut dyn editor_model::IdSource,
) -> Option<Transaction> {
    let index = table_of(doc, table)?.rows().len();
    if index >= doc.limits().table_rows {
        return None;
    }
    let row = ids.next_row();
    let tx = Transaction::new(Intent::Command).op(Op::InsertRow { table, index, row });
    Some(tx.select(Selection::cell_caret(table, CellKey::new(row, column), 0)))
}

/// Tab: the caret to the end of the next cell, in row order then down.
/// In the last cell, a row is added and the caret goes to its first
/// cell.
pub fn table_next_cell(
    doc: &Document,
    selection: &Selection,
    ids: &mut dyn editor_model::IdSource,
) -> Option<Transaction> {
    let (table, cell) = head_cell(doc, selection)?;
    let found = table_of(doc, table)?;
    match next_in_order(found, cell) {
        Some(next) => end_of(doc, table, next).map(moved),
        None => append_row(doc, table, found.columns().first()?.id, ids),
    }
}

/// Shift-Tab: the caret to the end of the cell before. In the first
/// cell, nothing.
pub fn table_previous_cell(doc: &Document, selection: &Selection) -> Option<Transaction> {
    let (table, cell) = head_cell(doc, selection)?;
    let previous = previous_in_order(table_of(doc, table)?, cell)?;
    end_of(doc, table, previous).map(moved)
}

/// Enter in a cell: the caret to the end of the cell below. In the last
/// row a row is added when that row has text, or is the only one; an
/// empty last row among others is removed instead, and the caret goes
/// to the block after the table, a new paragraph when that block has
/// no text.
pub fn table_cell_below(
    doc: &Document,
    selection: &Selection,
    ids: &mut dyn editor_model::IdSource,
) -> Option<Transaction> {
    let (table, cell) = head_cell(doc, selection)?;
    let found = table_of(doc, table)?;
    if let Some(below) = neighbour(found, cell, Toward::Down) {
        return end_of(doc, table, below).map(moved);
    }
    let has_text = found.columns().iter().any(|column| {
        let key = CellKey::new(cell.row, column.id);
        found.cell(key).is_some() || found.held_back(key)
    });
    if has_text || found.rows().len() == 1 {
        return append_row(doc, table, cell.column, ids);
    }
    let mut build = Builder::new(doc);
    build.push(Op::RemoveRow { table, row: cell.row })?;
    let caret = match doc.next_in_order(table).filter(|id| doc.edits_text(*id)) {
        Some(next) => next,
        None => build.paragraph_after(table, ids)?,
    };
    let mut tx = Transaction::new(Intent::Command).select(Selection::caret(caret, 0));
    tx.ops = build.ops;
    Some(tx)
}

/// Enter with cells selected: the caret to the end of the head cell.
pub fn table_enter_cells(doc: &Document, selection: &Selection) -> Option<Selection> {
    let cells = cells_at(doc, selection)?;
    end_of(doc, cells.table, cells.head)
}

/// The caret in the block before or after a table, or that block
/// selected when it has no text.
fn out_of(doc: &Document, table: BlockId, forward: bool) -> Option<Selection> {
    let id = match forward {
        true => doc.next_in_order(table)?,
        false => doc.prev_in_order(table)?,
    };
    if !doc.edits_text(id) {
        return Some(Selection::Blocks(vec![id]));
    }
    let offset = if forward { 0 } else { content(doc, id).map_or(0, |c| c.len()) };
    Some(Selection::caret(id, offset))
}

/// An arrow that leaves the caret's cell: Left at the start of its
/// text to the end of the cell before, Right at the end to the start
/// of the next, Up and Down (on the cell's first or last line, which
/// the view knows) to the cell above or below. Past the table's edge
/// the caret goes to the block before or after it. `None` where the
/// key moves inside the cell's text, or there is nowhere to go.
pub fn table_leave_cell(
    doc: &Document,
    selection: &Selection,
    toward: Toward,
) -> Option<Selection> {
    let at = cell_at(doc, selection)?;
    let found = table_of(doc, at.table)?;
    let len = cell_text(found, at.cell).len();
    let to = match toward {
        Toward::Left if at.head > 0 => return None,
        Toward::Right if at.head < len => return None,
        Toward::Left => previous_in_order(found, at.cell),
        Toward::Right => next_in_order(found, at.cell),
        Toward::Up | Toward::Down => neighbour(found, at.cell, toward),
    };
    match (to, toward) {
        (Some(cell), Toward::Left | Toward::Up) => end_of(doc, at.table, cell),
        (Some(cell), _) => Some(Selection::cell_caret(at.table, cell, 0)),
        (None, Toward::Left | Toward::Up) => out_of(doc, at.table, false),
        (None, _) => out_of(doc, at.table, true),
    }
}

/// Shift with an arrow. In a cell's text, where the caret would leave
/// the cell (Left at its start, Right at its end, Up and Down where
/// the view says), the selection becomes that cell and the next one
/// that way. With cells selected, the head cell moves, which grows or
/// shrinks the rectangle; it stops at the table's edge.
pub fn table_extend_cells(
    doc: &Document,
    selection: &Selection,
    toward: Toward,
) -> Option<Selection> {
    let (table, anchor, head) = match cell_at(doc, selection) {
        Some(at) => {
            let len = cell_text(table_of(doc, at.table)?, at.cell).len();
            let inside = match toward {
                Toward::Left => at.head > 0,
                Toward::Right => at.head < len,
                Toward::Up | Toward::Down => false,
            };
            if inside {
                return None;
            }
            (at.table, at.cell, at.cell)
        }
        None => {
            let cells = cells_at(doc, selection)?;
            (cells.table, cells.anchor, cells.head)
        }
    };
    let found = table_of(doc, table)?;
    let head = neighbour(found, head, toward)?;
    rectangle(found, table, anchor, head)
}

/// An arrow with cells selected: the cell next to the head cell that
/// way, alone. `None` at the table's edge.
pub fn table_step_cells(
    doc: &Document,
    selection: &Selection,
    toward: Toward,
) -> Option<Selection> {
    let cells = cells_at(doc, selection)?;
    let next = neighbour(table_of(doc, cells.table)?, cells.head, toward)?;
    Some(Selection::cell(cells.table, next))
}

/// An arrow that reaches a table from the block beside it: Right from
/// the end of the block before to the start of the first cell, Left
/// from the start of the block after to the end of the last cell, Down
/// into the first row and Up into the last (the view moves the caret
/// to the horizontal place).
pub fn table_enter(doc: &Document, table: BlockId, toward: Toward) -> Option<Selection> {
    let found = table_of(doc, table)?;
    let (first_row, last_row) = (*found.rows().first()?, *found.rows().last()?);
    let (first_column, last_column) = (found.columns().first()?.id, found.columns().last()?.id);
    match toward {
        Toward::Right | Toward::Down => {
            Some(Selection::cell_caret(table, CellKey::new(first_row, first_column), 0))
        }
        Toward::Left => end_of(doc, table, CellKey::new(last_row, last_column)),
        Toward::Up => end_of(doc, table, CellKey::new(last_row, first_column)),
    }
}
