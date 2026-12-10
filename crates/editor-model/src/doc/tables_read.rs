// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a store calls to bring a table in line with its replica: the
//! read rules of B36 applied to what the replica holds.

use std::collections::HashSet;
use std::sync::Arc;

use crate::table::{Cell, walked};
use crate::{BlockId, CellKey, Column, Content, Document, InlineText, ModelError, RowId, Table};

/// The reserved property of a table in canonical JSON (B40). A table
/// block that holds it in the replica reads as an unknown block.
pub const TABLE_KEY: &str = "$table";

/// What a cell key of the replica holds.
#[derive(Clone, Debug, PartialEq)]
pub enum CellRead {
    /// The cell's text; empty for an empty cell.
    Text(InlineText),
    /// Something other than the cell's text: the cell reads as empty
    /// and takes no edit.
    Held,
}

/// A table as a store read it, whole or in part.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableRead {
    /// The rows in the replica's order, or `None` when they were not
    /// read again. An ID listed again counts at its first place.
    pub rows: Option<Vec<RowId>>,
    /// The columns, likewise.
    pub columns: Option<Vec<Column>>,
    /// The cells read. A key that names no present row and column is
    /// ignored.
    pub cells: Vec<(CellKey, CellRead)>,
    /// Every cell was read: cells not listed are empty.
    pub whole: bool,
    /// The limit only the store sees that the table is past, as
    /// [`Document::over_limit`] names it: `Some(None)` for none, `None`
    /// to leave the flag as it is.
    pub flag: Option<Option<&'static str>>,
}

/// `items` with every ID after its first place left out.
fn first_places<T: Clone, K: std::hash::Hash + Eq>(items: Vec<T>, key: impl Fn(&T) -> K) -> Vec<T> {
    let mut seen = HashSet::with_capacity(items.len());
    items.into_iter().filter(|item| seen.insert(key(item))).collect()
}

impl Table {
    /// Applies what a store read; whether anything differs. A cell
    /// whose text is unchanged keeps its revision.
    fn take(&mut self, read: TableRead, rev: u64) -> bool {
        let mut changed = false;
        if let Some(flag) = read.flag.filter(|flag| *flag != self.flag) {
            self.flag = flag;
            changed = true;
        }
        if read.whole {
            let rows = read.rows.unwrap_or_default();
            changed |= self.take_lists(rows, read.columns.unwrap_or_default(), rev);
            // What was held and is not listed now is an empty cell.
            let listed: HashSet<CellKey> = read.cells.iter().map(|(key, _)| *key).collect();
            let mut gone: Vec<CellKey> = self.cells.iter().map(|(key, _)| *key).collect();
            gone.extend(self.held.iter().copied());
            walked(gone.len());
            for key in gone.into_iter().filter(|key| !listed.contains(key)) {
                changed |= self.set_cell(key, CellRead::Text(InlineText::new()), rev);
            }
        } else if read.rows.is_some() || read.columns.is_some() {
            // The lists are copied only when they were read again.
            let rows = read.rows.unwrap_or_else(|| self.rows.to_vec());
            let columns = read.columns.unwrap_or_else(|| self.columns.to_vec());
            changed |= self.take_lists(rows, columns, rev);
        }
        for (key, cell) in read.cells {
            if self.has_cell(key) {
                changed |= self.set_cell(key, cell, rev);
            }
        }
        changed
    }

    /// Takes new lists and leaves out the cells of rows and columns no
    /// longer listed; whether either list differed.
    fn take_lists(&mut self, rows: Vec<RowId>, columns: Vec<Column>, rev: u64) -> bool {
        walked(rows.len() + columns.len());
        let rows = first_places(rows, |row| *row);
        let columns = first_places(columns, |column| column.id);
        let mut changed = false;
        if *self.rows != rows {
            changed = true;
            let kept: HashSet<RowId> = rows.iter().copied().collect();
            let gone: Vec<RowId> =
                self.rows.iter().copied().filter(|row| !kept.contains(row)).collect();
            for row in gone {
                self.remove_row(row);
            }
            for row in &rows {
                if !self.has_row(*row) {
                    self.row_revs.insert(*row, rev);
                }
            }
            self.rows = Arc::new(rows);
        }
        if *self.columns != columns {
            changed = true;
            let kept: HashSet<_> = columns.iter().map(|column| column.id).collect();
            let gone = self.columns.iter().map(|column| column.id).filter(|id| !kept.contains(id));
            for id in gone.collect::<Vec<_>>() {
                self.remove_column(id);
            }
            self.columns = Arc::new(columns);
        }
        changed
    }

    /// Sets one cell of a listed row and column as read; whether it
    /// differed.
    fn set_cell(&mut self, key: CellKey, read: CellRead, rev: u64) -> bool {
        let held = matches!(read, CellRead::Held);
        let mut changed = false;
        if held != self.held_back(key) {
            let set = Arc::make_mut(&mut self.held);
            if held {
                set.insert(key)
            } else {
                set.remove(&key)
            };
            self.row_revs.insert(key.row, rev);
            changed = true;
        }
        let text = match read {
            CellRead::Text(text) => text,
            CellRead::Held => InlineText::new(),
        };
        if self.cell(key).map_or(text.is_empty(), |old| *old == text) {
            return changed;
        }
        if text.is_empty() {
            self.cells.remove(&key);
        } else {
            self.cells.insert(key, Arc::new(Cell { text, rev }));
        }
        self.row_revs.insert(key.row, rev);
        true
    }
}

impl Document {
    /// Brings a table block's rows, columns and cells in line with what
    /// a store read, and reports whether anything differed. Meant for
    /// stores; editing goes through [`Document::apply`].
    #[doc(hidden)]
    pub fn refresh_table(&mut self, id: BlockId, read: TableRead) -> Result<bool, ModelError> {
        let block = self.get(id).ok_or(ModelError::UnknownBlock(id))?;
        let Content::Table(table) = &block.content else { return Err(ModelError::NotTable(id)) };
        let mut table = Table::clone(table);
        let rev = self.inner.revision + 1;
        if !table.take(read, rev) {
            return Ok(false);
        }
        let inner = Arc::make_mut(&mut self.inner);
        inner.revision = rev;
        let before = inner.filled_of(id);
        inner.block_mut(id).content = Content::Table(Arc::new(table));
        inner.recount(before, id);
        inner.touch(id);
        Ok(true)
    }
}
