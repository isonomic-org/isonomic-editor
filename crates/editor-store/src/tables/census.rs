// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the store keeps of a table beside the snapshot, for the cell
//! limits of B35: the filled cells it holds back, so that they read as
//! empty, the cells another replica took past a cell's limits, and the
//! count of filled cells it had when the counts were last brought up
//! to date. A table's filled cells are the snapshot's and the ones held
//! back, so counting them walks no cell.

use std::collections::{HashMap, HashSet};

use editor_model::{BlockId, CellKey, CellRead, Document, Limits, ModelError, Table, TableRead};
use loro::LoroMap;

use super::lazy::Unread;
use super::read::listed;
use super::{columns_of, rows_of};

#[derive(Clone, Debug, Default)]
pub struct TableCensus {
    /// Filled cells held back past a cell limit.
    pub held: HashSet<CellKey>,
    /// Cells held past a cell's limits on text or marks, or that came
    /// without an atom attribute nested too deep.
    pub over: HashSet<CellKey>,
    /// The filled cells counted when the counts were last brought up
    /// to date.
    pub counted: usize,
    /// The replica lists more rows, or more columns, than the document
    /// holds.
    pub cut_rows: bool,
    pub cut_columns: bool,
}

impl TableCensus {
    /// The table's filled cells in the replica, of its rows and columns
    /// in the document: the snapshot's and those held back.
    pub fn filled(&self, table: &Table) -> usize {
        table.filled().saturating_add(self.held.len())
    }

    pub fn forget(&mut self, key: &CellKey) {
        self.held.remove(key);
        self.over.remove(key);
    }

    /// Notes what a read says of the cells it names, before the read
    /// goes to the snapshot: a filled cell held back reads as held, a
    /// cell past a cell's limits is noted, and atom attributes nested
    /// too deep are left out.
    pub fn note(&mut self, read: &mut TableRead, limits: &Limits) {
        let mut listed = HashSet::new();
        for (key, cell) in &mut read.cells {
            let text = match cell {
                CellRead::Text(text) if !text.is_empty() => text,
                _ => {
                    self.forget(key);
                    continue;
                }
            };
            listed.insert(*key);
            let deep = editor_model::trim_text(text, limits.cell_value_depth);
            if deep || text.len() > limits.cell_text_bytes || text.runs().len() > limits.cell_runs {
                self.over.insert(*key);
            } else {
                self.over.remove(key);
            }
            if self.held.contains(key) {
                *cell = CellRead::Held;
            }
        }
        if read.whole {
            // A cell not listed is empty.
            self.held.retain(|key| listed.contains(key));
            self.over.retain(|key| listed.contains(key));
        }
    }

    /// Lets go of cells whose row or column left the document.
    pub fn keep(&mut self, table: &Table) {
        self.held.retain(|key| table.has_cell(*key));
        self.over.retain(|key| table.has_cell(*key));
    }
}

/// Every table's census, and the document's count.
#[derive(Debug, Default)]
pub struct Census {
    pub tables: HashMap<BlockId, TableCensus>,
    /// The filled cells counted over all tables.
    pub total: usize,
    /// How many times the cells held back were worked out anew.
    pub passes: usize,
    /// The tables read since the counts were last brought up to date.
    pub read: HashSet<BlockId>,
    /// The rows of each table whose cells are not read yet (B36). A
    /// table not here is read whole.
    pub unread: HashMap<BlockId, Unread>,
    /// A change named cell objects in rows not read yet, so that the
    /// most those rows can hold grew.
    pub grew: bool,
}

impl Census {
    /// Drops a table's census, and its count from the document's.
    pub fn forget(&mut self, id: BlockId) {
        if let Some(left) = self.tables.remove(&id) {
            self.total = self.total.saturating_sub(left.counted);
        }
        self.unread.remove(&id);
    }

    /// The cell objects of rows not read yet, over all tables.
    pub fn unread_keys(&self) -> usize {
        self.unread.values().map(Unread::keys).sum()
    }

    /// The most filled cells the table, and the document, can hold: the
    /// filled cells counted and every cell object of rows not read. The
    /// cell objects of columns not in the document count too, so this
    /// can be more than a full read finds; it is never less.
    pub fn most(&self, id: BlockId) -> (usize, usize) {
        let unread = self.unread.get(&id).map_or(0, Unread::keys);
        let counted = self.tables.get(&id).map_or(0, |census| census.counted);
        (counted.saturating_add(unread), self.most_document())
    }

    /// The most filled cells the document can hold, as [`Census::most`].
    pub fn most_document(&self) -> usize {
        self.total.saturating_add(self.unread_keys())
    }
}

pub fn table_of(doc: &Document, id: BlockId) -> Option<&Table> {
    doc.get(id).and_then(|block| block.content.table())
}

/// Takes a read of a table, whose block's map is `meta`, into the
/// snapshot through its census; whether the snapshot changed.
pub fn take(
    doc: &mut Document,
    census: &mut TableCensus,
    (id, meta): (BlockId, &LoroMap),
    mut read: TableRead,
    limits: &Limits,
) -> Result<bool, ModelError> {
    census.note(&mut read, limits);
    let lists = read.whole || read.rows.is_some() || read.columns.is_some();
    let keys: Vec<CellKey> =
        if lists { Vec::new() } else { read.cells.iter().map(|(key, _)| *key).collect() };
    let changed = doc.refresh_table(id, read)?;
    let Some(table) = table_of(doc, id) else { return Ok(changed) };
    // A cell read whose row or column is not in the document, one
    // removed here perhaps, counts for nothing.
    for key in keys.iter().filter(|key| !table.has_cell(**key)) {
        census.forget(key);
    }
    if lists {
        census.keep(table);
        // Only a table at a limit can have had its list cut.
        census.cut_rows = table.rows().len() >= limits.table_rows
            && listed(rows_of(meta), limits.table_rows) > limits.table_rows;
        census.cut_columns = table.columns().len() >= limits.table_columns
            && listed(columns_of(meta), limits.table_columns) > limits.table_columns;
    }
    Ok(changed)
}
