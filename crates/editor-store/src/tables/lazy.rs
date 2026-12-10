// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The cells of a table not read yet (B36). Opening a document reads a
//! table's rows, columns and settings and the keys of its cells, never
//! a cell's text; the keys say which rows hold cell objects, so a row
//! can be read on its own later, and how many filled cells a row can
//! hold at most, so the cells read can be held to the cell limits
//! without reading the others.

use std::collections::HashMap;

use editor_model::{CellKey, ColumnId, RowId, Table};
use loro::LoroMap;

use super::{cells_of, parse_cell_key};

/// The rows of a table whose cells are not read yet, with the columns
/// of the cell objects each holds. A row not listed is read: its cells
/// are in the snapshot, or it holds none. Rows that are not in the
/// document may be listed too; they are read when they come in.
#[derive(Clone, Debug, Default)]
pub struct Unread {
    rows: HashMap<RowId, Vec<ColumnId>>,
    /// The cell objects of the rows listed.
    keys: usize,
}

impl Unread {
    /// Every row of the table that holds a cell object, from the keys of
    /// its cells alone.
    pub fn scan(meta: &LoroMap) -> Self {
        let mut out = Self::default();
        let Some(cells) = cells_of(meta) else { return out };
        for key in cells.keys() {
            if let Some(at) = parse_cell_key(&key) {
                out.rows.entry(at.row).or_default().push(at.column);
                out.keys += 1;
            }
        }
        out
    }

    /// The cell objects of the rows not read, those of rows not in the
    /// document and of columns not in it included: at least as many as
    /// the filled cells among them.
    pub fn keys(&self) -> usize {
        self.keys
    }

    pub fn has(&self, row: RowId) -> bool {
        self.rows.contains_key(&row)
    }

    /// The cell objects of a row not read; 0 for a row that is read.
    pub fn len_of(&self, row: RowId) -> usize {
        self.rows.get(&row).map_or(0, Vec::len)
    }

    /// Every row and column ID the keys name.
    pub fn ids(&self) -> impl Iterator<Item = u128> + '_ {
        self.rows.iter().flat_map(|(row, columns)| {
            std::iter::once(row.0).chain(columns.iter().map(|column| column.0))
        })
    }

    /// Marks a row read: the keys of its cells in the table's columns,
    /// to be read now. `None` for a row that was read.
    pub fn take(&mut self, row: RowId, table: &Table) -> Option<Vec<CellKey>> {
        let columns = self.rows.remove(&row)?;
        self.keys -= columns.len();
        let keys = columns.into_iter().filter(|column| table.column(*column).is_some());
        Some(keys.map(|column| CellKey::new(row, column)).collect())
    }

    /// Marks a row read whose cells were read some other way.
    pub fn forget(&mut self, row: RowId) {
        if let Some(columns) = self.rows.remove(&row) {
            self.keys -= columns.len();
        }
    }

    /// Notes a cell key a change named in a row not read; whether the
    /// key is new. A key in a row that is read is not noted: the cell
    /// is read with the change.
    pub fn note(&mut self, key: CellKey) -> bool {
        let Some(columns) = self.rows.get_mut(&key.row) else { return false };
        if columns.contains(&key.column) {
            return false;
        }
        columns.push(key.column);
        self.keys += 1;
        true
    }

    /// The rows of the table not read yet, in its order.
    pub fn rows_in<'a>(&'a self, table: &'a Table) -> impl Iterator<Item = RowId> + 'a {
        table.rows().iter().copied().filter(|row| self.has(*row))
    }

    /// Whether a row of the table in the document is not read yet.
    pub fn pending_in(&self, table: &Table) -> bool {
        if self.rows.len() < table.rows().len() {
            self.rows.keys().any(|row| table.has_row(*row))
        } else {
            table.rows().iter().any(|row| self.has(*row))
        }
    }
}

thread_local! {
    static READ: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Counts one cell object looked at for what it holds.
pub(crate) fn looked_at() {
    READ.with(|read| read.set(read.get().saturating_add(1)));
}

/// How many cell objects have been looked at for what they hold on
/// this thread so far: for tests that check that opening a document
/// decodes no cell.
#[doc(hidden)]
pub fn cells_read() -> u64 {
    READ.with(std::cell::Cell::get)
}
