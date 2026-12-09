// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The table operations (B34) on a document: what they refuse, the
//! limits that bind edits made here (B35), and how they are made.

use std::sync::Arc;

use super::{Inner, range_fits};
use crate::bounds::runs_after;
use crate::nesting::text_too_deep;
use crate::{
    BlockId, ColumnSetting, Content, Document, InlineText, ModelError, Op, Table, TableDraft,
    width_fits,
};

const ROWS: &str = "table rows";
const COLUMNS: &str = "table columns";
const CELLS: &str = "table cells";
const DOCUMENT_CELLS: &str = "cells per document";
const CELL_TEXT: &str = "text per cell";
const CELL_RUNS: &str = "marks per cell";
const CELL_NESTING: &str = "value nesting in a cell";

impl Document {
    /// The table a table operation names.
    fn table_of(&self, id: BlockId) -> Result<&Table, ModelError> {
        let block = self.get(id).ok_or(ModelError::UnknownBlock(id))?;
        block.content.table().ok_or(ModelError::NotTable(id))
    }

    /// Refuses a table operation that names a table, row, column, cell,
    /// index or range that is not there, or a row or column that is.
    pub(super) fn check_table(&self, op: &Op) -> Result<(), ModelError> {
        let table = self.table_of(op.target())?;
        let row = |row| if table.has_row(row) { Ok(()) } else { Err(ModelError::UnknownRow(row)) };
        let column = |id| match table.column(id) {
            Some(_) => Ok(()),
            None => Err(ModelError::UnknownColumn(id)),
        };
        let within = |index: usize, len: usize| {
            if index <= len { Ok(()) } else { Err(ModelError::BadIndex) }
        };
        let (rows, columns) = (table.rows().len(), table.columns().len());
        match op {
            Op::InsertRow { index, row, .. } => {
                if table.has_row(*row) {
                    return Err(ModelError::DuplicateRow(*row));
                }
                within(*index, rows)
            }
            Op::RemoveRow { row: id, .. } => row(*id),
            Op::MoveRow { row: id, index, .. } => {
                row(*id)?;
                within(*index, rows - 1)
            }
            Op::InsertColumn { index, column: new, .. } => {
                if table.column(new.id).is_some() {
                    return Err(ModelError::DuplicateColumn(new.id));
                }
                if !new.fits() {
                    return Err(ModelError::Unfit("column width".into()));
                }
                within(*index, columns)
            }
            Op::RemoveColumn { column: id, .. } => column(*id),
            Op::MoveColumn { column: id, index, .. } => {
                column(*id)?;
                within(*index, columns - 1)
            }
            Op::SetColumn { column: id, set, .. } => {
                column(*id)?;
                match set {
                    ColumnSetting::Width(Some(width)) if !width_fits(*width) => {
                        Err(ModelError::Unfit("column width".into()))
                    }
                    _ => Ok(()),
                }
            }
            Op::ReplaceCellText { cell, range, .. }
            | Op::AddCellMark { cell, range, .. }
            | Op::RemoveCellMark { cell, range, .. } => {
                if !table.has_cell(*cell) {
                    return Err(ModelError::UnknownCell(*cell));
                }
                // Its offsets would not be those of the text it holds.
                if table.held_back(*cell) {
                    return Err(ModelError::Limit(CELLS));
                }
                let text = table.cell(*cell).map_or("", InlineText::text);
                range_fits(text, range.start, range.end)
            }
            _ => Ok(()),
        }
    }

    /// Refuses a table edit that would take the table or a cell past a
    /// limit and make it larger. The operation has passed
    /// [`Document::check_table`].
    pub(crate) fn table_bounds(&self, op: &Op) -> Result<(), ModelError> {
        let limits = self.limits();
        let table = self.table_of(op.target())?;
        let empty = InlineText::new();
        let text = |key| table.cell(key).unwrap_or(&empty);
        match op {
            Op::InsertRow { .. } if table.rows().len() >= limits.table_rows => {
                Err(ModelError::Limit(ROWS))
            }
            Op::InsertColumn { .. } if table.columns().len() >= limits.table_columns => {
                Err(ModelError::Limit(COLUMNS))
            }
            Op::ReplaceCellText { cell, range, with, .. } => {
                if text_too_deep(with, limits.cell_value_depth) {
                    return Err(ModelError::Limit(CELL_NESTING));
                }
                let inline = text(*cell);
                let old = inline.len();
                let removed = range.end.saturating_sub(range.start);
                let new = old.saturating_sub(removed).saturating_add(with.len());
                if new > limits.cell_text_bytes && new > old {
                    return Err(ModelError::Limit(CELL_TEXT));
                }
                if old == 0 && new > 0 {
                    if table.filled() >= limits.table_cells {
                        return Err(ModelError::Limit(CELLS));
                    }
                    if self.filled_cells() >= limits.document_cells {
                        return Err(ModelError::Limit(DOCUMENT_CELLS));
                    }
                }
                // At most this many runs: the runs the range covers go,
                // at most two pieces stay.
                let most = inline.runs().len() + 2 + with.runs().len();
                let edit = |text: &mut InlineText| text.replace(range.clone(), with);
                runs_after(inline, limits.cell_runs, most, edit, CELL_RUNS)
            }
            Op::AddCellMark { cell, range, mark, .. } => {
                let inline = text(*cell);
                let most = inline.runs().len() + 2;
                let edit = |text: &mut InlineText| text.add_mark(range.clone(), mark);
                runs_after(inline, limits.cell_runs, most, edit, CELL_RUNS)
            }
            Op::RemoveCellMark { cell, range, kind, .. } => {
                let inline = text(*cell);
                let most = inline.runs().len() + 2;
                let edit = |text: &mut InlineText| text.remove_mark(range.clone(), *kind);
                runs_after(inline, limits.cell_runs, most, edit, CELL_RUNS)
            }
            _ => Ok(()),
        }
    }

    /// Refuses a table to insert that is past a limit, as a paste of
    /// one is.
    pub(crate) fn draft_bounds(&self, draft: &TableDraft) -> Result<(), ModelError> {
        let limits = self.limits();
        if draft.rows.len() > limits.table_rows {
            return Err(ModelError::Limit(ROWS));
        }
        if draft.columns.len() > limits.table_columns {
            return Err(ModelError::Limit(COLUMNS));
        }
        let filled = draft.filled();
        if filled > limits.table_cells || filled > limits.table_cell_objects {
            return Err(ModelError::Limit(CELLS));
        }
        if self.filled_cells().saturating_add(filled) > limits.document_cells {
            return Err(ModelError::Limit(DOCUMENT_CELLS));
        }
        for (_, text) in &draft.cells {
            if text.len() > limits.cell_text_bytes {
                return Err(ModelError::Limit(CELL_TEXT));
            }
            if text.runs().len() > limits.cell_runs {
                return Err(ModelError::Limit(CELL_RUNS));
            }
            if text_too_deep(text, limits.cell_value_depth) {
                return Err(ModelError::Limit(CELL_NESTING));
            }
        }
        Ok(())
    }

    /// The table limit a table is past, if any, as
    /// [`Document::over_limit`] names it.
    pub(crate) fn table_over(&self, table: &Table) -> Option<&'static str> {
        let limits = self.limits();
        if table.rows().len() > limits.table_rows {
            Some(ROWS)
        } else if table.columns().len() > limits.table_columns {
            Some(COLUMNS)
        } else if table.filled() > limits.table_cells || !table.held.is_empty() || table.flagged {
            Some(CELLS)
        } else {
            None
        }
    }
}

impl Inner {
    /// Makes a table operation that [`Document::check_table`] accepted.
    pub(super) fn perform_table(&mut self, op: &Op) -> Result<(), ModelError> {
        let (id, rev) = (op.target(), self.revision);
        let Content::Table(table) = &mut self.block_mut(id).content else {
            return Err(ModelError::NotTable(id));
        };
        let table = Arc::make_mut(table);
        match op {
            Op::InsertRow { index, row, .. } => table.insert_row(*index, *row, rev),
            Op::RemoveRow { row, .. } => table.remove_row(*row),
            Op::MoveRow { row, index, .. } => table.move_row(*row, *index),
            Op::InsertColumn { index, column, .. } => table.insert_column(*index, *column),
            Op::RemoveColumn { column, .. } => table.remove_column(*column),
            Op::MoveColumn { column, index, .. } => table.move_column(*column, *index),
            Op::SetColumn { column, set, .. } => table.set_column(*column, *set),
            Op::ReplaceCellText { cell, range, with, .. } => {
                table.edit_cell(*cell, rev, |text| text.replace(range.clone(), with))?;
            }
            Op::AddCellMark { cell, range, mark, .. } => {
                table.edit_cell(*cell, rev, |text| text.add_mark(range.clone(), mark))?;
            }
            Op::RemoveCellMark { cell, range, kind, .. } => {
                table.edit_cell(*cell, rev, |text| text.remove_mark(range.clone(), *kind))?;
            }
            _ => {}
        }
        self.touch(id);
        Ok(())
    }
}
