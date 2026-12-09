// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The edits a table takes. The document has checked each one
//! ([`crate::Document::apply`]); an edit that does not fit anyway
//! changes nothing rather than panic.

use std::collections::HashSet;
use std::sync::Arc;

use crate::table::{Cell, Shards};
use crate::{CellKey, ColumnId, ColumnSetting, InlineText, ModelError, RowId, Table, TableDraft};

impl Table {
    /// Builds a table from a draft that [`TableDraft::check`] accepted.
    pub(crate) fn from_draft(draft: &TableDraft, rev: u64) -> Self {
        let mut table = Self::new();
        let mut row_revs = Shards::new();
        for row in &draft.rows {
            row_revs.insert(*row, rev);
        }
        table.rows = Arc::new(draft.rows.clone());
        table.columns = Arc::new(draft.columns.clone());
        table.row_revs = row_revs;
        for (key, text) in &draft.cells {
            if !text.is_empty() && table.has_cell(*key) {
                table.cells.insert(*key, Arc::new(Cell { text: text.clone(), rev }));
            }
        }
        table
    }

    pub(crate) fn insert_row(&mut self, index: usize, row: RowId, rev: u64) {
        if self.has_row(row) || index > self.rows.len() {
            return;
        }
        Arc::make_mut(&mut self.rows).insert(index, row);
        self.row_revs.insert(row, rev);
    }

    pub(crate) fn remove_row(&mut self, row: RowId) {
        let Some(at) = self.row_index(row) else { return };
        Arc::make_mut(&mut self.rows).remove(at);
        crate::table::walked(self.rows.len() + self.columns.len());
        self.row_revs.remove(&row);
        for column in self.columns.iter() {
            self.cells.remove(&CellKey::new(row, column.id));
        }
        self.unhold(|key| key.row == row);
    }

    pub(crate) fn move_row(&mut self, row: RowId, index: usize) {
        let Some(at) = self.row_index(row) else { return };
        if index >= self.rows.len() {
            return;
        }
        let rows = Arc::make_mut(&mut self.rows);
        rows.remove(at);
        rows.insert(index, row);
    }

    pub(crate) fn insert_column(&mut self, index: usize, column: crate::Column) {
        if self.column(column.id).is_some() || index > self.columns.len() {
            return;
        }
        Arc::make_mut(&mut self.columns).insert(index, column);
    }

    pub(crate) fn remove_column(&mut self, id: ColumnId) {
        let Some(at) = self.column_index(id) else { return };
        Arc::make_mut(&mut self.columns).remove(at);
        crate::table::walked(self.rows.len() + self.columns.len());
        let rows = Arc::clone(&self.rows);
        for row in rows.iter() {
            self.cells.remove(&CellKey::new(*row, id));
        }
        self.unhold(|key| key.column == id);
    }

    pub(crate) fn move_column(&mut self, id: ColumnId, index: usize) {
        let Some(at) = self.column_index(id) else { return };
        if index >= self.columns.len() {
            return;
        }
        let columns = Arc::make_mut(&mut self.columns);
        let column = columns.remove(at);
        columns.insert(index, column);
    }

    pub(crate) fn set_column(&mut self, id: ColumnId, set: ColumnSetting) {
        let Some(at) = self.column_index(id) else { return };
        let column = &mut Arc::make_mut(&mut self.columns)[at];
        match set {
            ColumnSetting::Width(width) => column.width = width,
            ColumnSetting::Align(align) => column.align = align,
        }
    }

    /// Edits a cell's text in place. A cell left empty is no cell.
    pub(crate) fn edit_cell(
        &mut self,
        key: CellKey,
        rev: u64,
        edit: impl FnOnce(&mut InlineText) -> Result<(), ModelError>,
    ) -> Result<(), ModelError> {
        if !self.has_cell(key) {
            return Err(ModelError::UnknownCell(key));
        }
        let mut text = self.cell(key).cloned().unwrap_or_default();
        edit(&mut text)?;
        let was = self.cell(key).is_some();
        if text.is_empty() {
            self.cells.remove(&key);
        } else if let Some(cell) = self.cells.get_mut(&key) {
            *cell = Arc::new(Cell { text, rev });
        } else {
            self.cells.insert(key, Arc::new(Cell { text, rev }));
        }
        if was || self.cell(key).is_some() {
            self.row_revs.insert(key.row, rev);
        }
        Ok(())
    }

    fn unhold(&mut self, gone: impl Fn(&CellKey) -> bool) {
        if self.held.iter().any(&gone) {
            Arc::make_mut(&mut self.held).retain(|key| !gone(key));
        }
    }
}

impl TableDraft {
    /// Refuses a draft with a repeated row, column or cell, a cell that
    /// names no row or no column of the draft, or a column setting out
    /// of range.
    pub fn check(&self) -> Result<(), ModelError> {
        let mut rows = HashSet::with_capacity(self.rows.len());
        if let Some(row) = self.rows.iter().find(|row| !rows.insert(**row)) {
            return Err(ModelError::DuplicateRow(*row));
        }
        let mut columns = HashSet::with_capacity(self.columns.len());
        if let Some(column) = self.columns.iter().find(|column| !columns.insert(column.id)) {
            return Err(ModelError::DuplicateColumn(column.id));
        }
        if self.columns.iter().any(|column| !column.fits()) {
            return Err(ModelError::Unfit("column width".into()));
        }
        let mut cells = HashSet::with_capacity(self.cells.len());
        for (key, _) in &self.cells {
            if !rows.contains(&key.row) || !columns.contains(&key.column) {
                return Err(ModelError::UnknownCell(*key));
            }
            if !cells.insert(*key) {
                return Err(ModelError::DuplicateCell(*key));
            }
        }
        Ok(())
    }
}
