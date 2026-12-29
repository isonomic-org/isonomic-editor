// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Holding tables to the cell limits on load and remote update (B35).
//! Filled cells count in document order, then row order, then column
//! order; a filled cell past the table's or the document's limit is
//! held back. The counts are kept as the snapshot changes, and which
//! cells are held back is worked out anew only when a count changed
//! while one is past a limit or cells are held back, so a keystroke in
//! a cell walks no other cell. What is held back depends only on what
//! the replica holds, so the snapshot is what a fresh load gives.

use std::collections::{HashMap, HashSet};

use editor_model::{BlockId, CellKey, Changes, ColumnId, RowId, TableRead};

use super::Store;
use crate::tables::census::{table_of, take};
use crate::tables::{self, read::Named};

impl Store {
    /// Takes a read of a table into the snapshot; whether it changed.
    pub(super) fn take_table(&mut self, id: BlockId, read: TableRead) -> Option<bool> {
        let meta = &self.handles.get(&id)?.meta;
        // Its counts and flag are brought up to date with the others.
        self.census.read.insert(id);
        let census = self.census.tables.entry(id).or_default();
        take(&mut self.snapshot, census, (id, meta), read, &self.limits).ok()
    }

    /// Reads a table block whole, when it is a table.
    pub(super) fn read_whole(&mut self, id: BlockId) {
        if table_of(&self.snapshot, id).is_none() {
            return;
        }
        let Some(handles) = self.handles.get(&id) else { return };
        let read = tables::read::whole(&handles.meta, &self.limits);
        // A table read whole starts again.
        self.census.forget(id);
        self.take_table(id, read);
    }

    /// After a local edit of a table's rows or columns: when the replica
    /// lists more than the document holds, an element left out may now
    /// come in.
    pub(super) fn lists_again(&mut self, id: BlockId) -> Option<bool> {
        let handles = self.handles.get(&id)?;
        let table = table_of(&self.snapshot, id)?;
        let longer = |list: Option<loro::LoroMovableList>, held: usize| {
            list.is_some_and(|list| list.len() > held)
        };
        if !longer(tables::rows_of(&handles.meta), table.rows().len())
            && !longer(tables::columns_of(&handles.meta), table.columns().len())
        {
            return Some(false);
        }
        let named = Named { lists: true, cells: Vec::new() };
        let table = table.clone();
        let read = self.read_named(id, &table, &named);
        let keys: Vec<CellKey> = read.cells.iter().map(|(key, _)| *key).collect();
        self.touched.extend(keys.into_iter().map(|key| (id, key)));
        self.take_table(id, read)
    }

    /// Brings the counts up to date after the snapshot changed, for the
    /// tables `changes` names and those whose cells were read, or for
    /// every table when given the full list. Works out anew which cells are held back
    /// when a count changed while one is past a limit or cells are held
    /// back, and flags the tables past a limit only the store sees. The
    /// tables whose reading changed.
    pub(super) fn settle_cells(
        &mut self,
        changes: &Changes,
        all: Option<Vec<BlockId>>,
    ) -> Vec<BlockId> {
        let mut named: Vec<BlockId> = if let Some(tables) = all {
            self.census.read.clear();
            tables
        } else {
            let mut seen = HashSet::new();
            let ids = changes.added.iter().chain(&changes.changed).chain(&changes.rows).copied();
            let read = std::mem::take(&mut self.census.read);
            ids.chain(self.touched.iter().map(|(id, _)| *id))
                .chain(read)
                .filter(|id| seen.insert(*id))
                .collect()
        };
        named.retain(|id| table_of(&self.snapshot, *id).is_some());
        // A row or column removed here changed the snapshot alone: the
        // census lets go of its cells too.
        for id in &changes.rows {
            if let (Some(table), Some(census)) =
                (table_of(&self.snapshot, *id), self.census.tables.get_mut(id))
            {
                census.keep(table);
            }
        }
        // Order decides which cells are held back.
        let mut moved = !changes.rows.is_empty() || !changes.moved.is_empty();
        let census = &mut self.census;
        let gone: Vec<BlockId> = census
            .tables
            .keys()
            .copied()
            .filter(|id| table_of(&self.snapshot, *id).is_none())
            .collect();
        for id in gone {
            if let Some(left) = census.tables.remove(&id) {
                census.total = census.total.saturating_sub(left.counted);
                moved |= left.counted > 0;
            }
            census.unread.remove(&id);
        }
        census.unread.retain(|id, _| table_of(&self.snapshot, *id).is_some());
        // Cell objects named in rows not read yet raise what those rows
        // can hold.
        moved |= std::mem::take(&mut census.grew);
        moved |= self.recount(&named);
        // Cells could be held back when the most the cells read and the
        // rows not read can hold passes a limit.
        let census = &self.census;
        let limits = &self.limits;
        let past = census.total.saturating_add(census.unread_keys()) > limits.document_cells
            || census
                .tables
                .iter()
                .any(|(id, t)| !t.held.is_empty() || census.most(*id).0 > limits.table_cells);
        let mut out = if moved && past { self.work_out() } else { Vec::new() };
        // Tables working it out read, rows not read before among them,
        // are flagged too.
        for id in std::mem::take(&mut self.census.read) {
            if !named.contains(&id) && table_of(&self.snapshot, id).is_some() {
                named.push(id);
            }
        }
        for id in named {
            if self.flag(id) && !out.contains(&id) {
                out.push(id);
            }
        }
        out
    }

    /// Brings the filled cells counted for `ids` up to date; whether a
    /// count changed.
    fn recount(&mut self, ids: &[BlockId]) -> bool {
        let census = &mut self.census;
        let mut moved = false;
        for id in ids {
            let Some(table) = table_of(&self.snapshot, *id) else { continue };
            let entry = census.tables.entry(*id).or_default();
            let now = entry.filled(table);
            if now != entry.counted {
                census.total = census.total.saturating_sub(entry.counted).saturating_add(now);
                entry.counted = now;
                moved = true;
            }
        }
        moved
    }

    /// Works out anew which filled cells are held back, over every
    /// table in document order, and reads again the cells that change.
    /// Rows not read yet that could change it for a cell read are read
    /// first, so it is exact for every cell read.
    fn work_out(&mut self) -> Vec<BlockId> {
        let mut out = Vec::new();
        let needed = self.needed();
        if !needed.is_empty() {
            let mut read = Vec::new();
            for (id, rows) in needed {
                if self.read_unread(id, rows) {
                    out.push(id);
                }
                read.push(id);
            }
            self.recount(&read);
        }
        self.census.passes += 1;
        let (most_table, most_document) = (self.limits.table_cells, self.limits.document_cells);
        let mut taken_document = 0usize;
        for id in self.snapshot.flat() {
            let Some(table) = table_of(&self.snapshot, id).cloned() else { continue };
            let census = self.census.tables.entry(id).or_default();
            let rows: HashMap<RowId, usize> =
                table.rows().iter().enumerate().map(|(at, row)| (*row, at)).collect();
            let columns: HashMap<ColumnId, usize> =
                table.columns().iter().enumerate().map(|(at, column)| (column.id, at)).collect();
            let mut keys: Vec<CellKey> =
                table.filled_cells().into_iter().map(|(key, _)| key).collect();
            keys.extend(census.held.iter().copied().filter(|key| table.has_cell(*key)));
            keys.sort_by_key(|key| {
                (rows.get(&key.row).copied(), columns.get(&key.column).copied())
            });
            let mut taken = 0usize;
            let mut held = HashSet::new();
            for key in keys {
                if taken < most_table && taken_document < most_document {
                    taken += 1;
                    taken_document += 1;
                } else {
                    held.insert(key);
                }
            }
            let flips: Vec<CellKey> = held.symmetric_difference(&census.held).copied().collect();
            if flips.is_empty() {
                continue;
            }
            census.held = held;
            let Some(handles) = self.handles.get(&id) else { continue };
            let read = TableRead {
                cells: tables::read::cells(&handles.meta, flips.iter().copied(), &self.limits),
                ..TableRead::default()
            };
            if self.take_table(id, read).unwrap_or(false) && !out.contains(&id) {
                out.push(id);
            }
            self.touched.extend(flips.into_iter().map(|key| (id, key)));
        }
        out
    }

    /// Flags the table past a limit only the store sees: rows or
    /// columns left out, as many cell objects as the limit or more, or
    /// a cell past a cell's limits. Whether the flag changed.
    fn flag(&mut self, id: BlockId) -> bool {
        let (Some(table), Some(handles)) = (table_of(&self.snapshot, id), self.handles.get(&id))
        else {
            return false;
        };
        let census = self.census.tables.get(&id);
        let flag = if census.is_some_and(|census| census.cut_rows) {
            Some("table rows")
        } else if census.is_some_and(|census| census.cut_columns) {
            Some("table columns")
        } else if census.is_some_and(|census| !census.over.is_empty())
            || tables::read::objects(&handles.meta) >= self.limits.table_cell_objects
        {
            Some("table cells")
        } else {
            None
        };
        if flag == table.flag() {
            return false;
        }
        let read = TableRead { flag: Some(flag), ..TableRead::default() };
        self.snapshot.refresh_table(id, read).unwrap_or(false)
    }

    /// How many times the cells held back were worked out anew.
    #[doc(hidden)]
    pub fn cell_passes(&self) -> usize {
        self.census.passes
    }

    /// The filled cells counted per table, and for the document.
    #[doc(hidden)]
    pub fn cell_counts(&self) -> (std::collections::BTreeMap<BlockId, usize>, usize) {
        let tables = self.census.tables.iter().map(|(id, census)| (*id, census.counted));
        (tables.filter(|(_, counted)| *counted > 0).collect(), self.census.total)
    }
}
