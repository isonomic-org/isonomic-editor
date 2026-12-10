// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading table cells after opening (B36). Opening reads a table's
//! rows, columns and settings and the keys of its cells; the cells of a
//! row are read when the row is asked for (`read_rows`), when an edit
//! touches them, or in bounded slices (`read_more`), until every table
//! is read. A row not read shows no cells. The cells read are held to
//! the cell limits exactly: when the cells of rows not read could
//! change which of them are held back, those rows are read first.

use std::collections::HashMap;

use editor_model::{BlockId, CellKey, CellRead, Changes, Op, RowId, Table, TableRead, Transaction};

use super::Store;
use super::tally::Tally;
use crate::tables::census::table_of;
use crate::tables::lazy::Unread;
use crate::tables::read::Named;
use crate::tables::{self, parse_cell_key};

impl Store {
    /// Whether the cells of some row of a table are not read yet.
    pub fn pending(&self) -> bool {
        let census = &self.census;
        census.unread.iter().any(|(id, unread)| {
            table_of(&self.snapshot, *id).is_some_and(|table| unread.pending_in(table))
        })
    }

    /// Whether the cells of some row of the table are not read yet.
    pub fn table_pending(&self, table: BlockId) -> bool {
        match (self.census.unread.get(&table), table_of(&self.snapshot, table)) {
            (Some(unread), Some(held)) => unread.pending_in(held),
            _ => false,
        }
    }

    /// Whether the cells of the row are not read yet. Such a row shows
    /// no cells; a row that holds no cell object is always read.
    pub fn row_pending(&self, table: BlockId, row: RowId) -> bool {
        self.census.unread.get(&table).is_some_and(|unread| unread.has(row))
            && table_of(&self.snapshot, table).is_some_and(|held| held.has_row(row))
    }

    /// Reads the cells of `rows` of the table `table` that are not read
    /// yet, as for the rows on screen, and reports what came in. Which
    /// of them are held back past a cell limit is exact: when the rows
    /// before them, here or in an earlier table, could hold enough
    /// filled cells to change it, those are read too, so a call can read
    /// more than the rows it names.
    pub fn read_rows(&mut self, table: BlockId, rows: &[RowId]) -> Changes {
        self.reading(|store| {
            if store.read_unread(table, rows.iter().copied()) { vec![table] } else { Vec::new() }
        })
    }

    /// Reads every row of the table that is not read yet. A caller that
    /// copies, duplicates, finds in or exports a whole table from the
    /// snapshot calls it first, or [`Store::read_all`].
    pub fn read_table(&mut self, table: BlockId) -> Changes {
        let rows = match (self.census.unread.get(&table), table_of(&self.snapshot, table)) {
            (Some(unread), Some(held)) => unread.rows_in(held).collect(),
            _ => Vec::new(),
        };
        self.read_rows(table, &rows)
    }

    /// Reads more cells not read yet, about `budget` cell objects of
    /// them, in whole rows, in document order and row order: at least
    /// one row while any is left. For reading in the background, slice
    /// by slice, until [`Store::pending`] is false. It can read more
    /// than `budget`: when the cells read could be held back past a cell
    /// limit for what earlier rows not read hold, those rows are read
    /// too, so that what is held back stays exact (B36).
    pub fn read_more(&mut self, budget: usize) -> Changes {
        self.reading(|store| store.read_some(budget))
    }

    /// Reads every cell not read yet.
    pub fn read_all(&mut self) -> Changes {
        self.read_more(usize::MAX)
    }

    /// Reads about `budget` cell objects of rows not read, at least one
    /// row while any is left; the tables whose reading changed.
    fn read_some(&mut self, budget: usize) -> Vec<BlockId> {
        let mut spent = 0usize;
        let mut out = Vec::new();
        for id in self.unread_order() {
            if spent >= budget.max(1) {
                break;
            }
            let (Some(unread), Some(table)) =
                (self.census.unread.get(&id), table_of(&self.snapshot, id))
            else {
                self.census.unread.remove(&id);
                continue;
            };
            let mut rows = Vec::new();
            for row in unread.rows_in(table) {
                let cost = unread.len_of(row);
                if spent > 0 && spent.saturating_add(cost) > budget {
                    break;
                }
                spent = spent.saturating_add(cost);
                rows.push(row);
            }
            if self.read_unread(id, rows) {
                out.push(id);
            }
        }
        out
    }

    /// The tables with rows not read, in document order.
    fn unread_order(&self) -> Vec<BlockId> {
        if self.census.unread.len() < 2 {
            return self.census.unread.keys().copied().collect();
        }
        let flat = self.snapshot.flat();
        let mut ids: Vec<BlockId> =
            flat.into_iter().filter(|id| self.census.unread.contains_key(id)).collect();
        // A table no longer in the document is let go of last.
        ids.extend(self.census.unread.keys().filter(|id| !self.snapshot.contains(**id)));
        ids
    }

    /// Runs a read and reports what it changed, cells held back or let
    /// go included.
    fn reading(&mut self, read: impl FnOnce(&mut Self) -> Vec<BlockId>) -> Changes {
        let old = self.snapshot.clone();
        let mut tally = Tally::default();
        for id in read(self) {
            tally.changed(id);
        }
        for id in self.settle_cells(tally.changes(), false) {
            tally.changed(id);
        }
        let changes = tally.into_changes();
        self.with_text(&old, changes)
    }

    /// Reads the cells of the rows of a table that are listed and not
    /// read yet; whether the snapshot changed.
    pub(super) fn read_unread(
        &mut self,
        id: BlockId,
        rows: impl IntoIterator<Item = RowId>,
    ) -> bool {
        let Some(table) = table_of(&self.snapshot, id) else {
            self.census.unread.remove(&id);
            return false;
        };
        let Some(unread) = self.census.unread.get_mut(&id) else { return false };
        let mut keys: Vec<CellKey> = Vec::new();
        for row in rows {
            if table.has_row(row) {
                keys.extend(unread.take(row, table).into_iter().flatten());
            }
        }
        if !unread.pending_in(table) {
            // Rows not in the document are read when they come in.
            self.census.unread.remove(&id);
        }
        let Some(handles) = self.handles.get(&id) else { return false };
        if keys.is_empty() {
            return false;
        }
        let read = TableRead {
            cells: tables::read::cells(&handles.meta, keys.iter().copied(), &self.limits),
            ..TableRead::default()
        };
        let changed = self.take_table(id, read).unwrap_or(false);
        self.touched.extend(keys.into_iter().map(|key| (id, key)));
        changed
    }

    /// Before a transaction: reads the rows whose cells it edits, so the
    /// model checks it against their text. Then, when the cells it
    /// fills (empty cells it writes text into, and the filled cells of
    /// tables it inserts), added to the most the rows not read can hold,
    /// could take a table or the document past a cell limit, everything
    /// is read, so the model's counts are exact: a store with rows not
    /// read accepts and refuses exactly what one that read them all
    /// does. The tables whose reading changed.
    pub(super) fn read_for(&mut self, tx: &Transaction) -> Vec<BlockId> {
        if self.census.unread.is_empty() {
            return Vec::new();
        }
        let cells: Vec<(BlockId, RowId)> =
            tx.ops.iter().filter_map(|op| op.cell().map(|cell| (op.target(), cell.row))).collect();
        let drafts: usize = tx
            .ops
            .iter()
            .filter_map(|op| match op {
                Op::InsertBlock { block, .. } => block.table.as_ref().map(|draft| draft.filled()),
                _ => None,
            })
            .fold(0, usize::saturating_add);
        if cells.is_empty() && drafts == 0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (id, row) in cells {
            if self.read_unread(id, [row]) && !out.contains(&id) {
                out.push(id);
            }
        }
        self.settle_read(&mut out);
        if self.fills_past(tx, drafts) {
            for id in self.read_some(usize::MAX) {
                if !out.contains(&id) {
                    out.push(id);
                }
            }
            self.settle_read(&mut out);
        }
        out
    }

    /// Brings the counts up to date after reading `out`, adding the
    /// tables whose holding back changed.
    fn settle_read(&mut self, out: &mut Vec<BlockId>) {
        if out.is_empty() {
            return;
        }
        let changes = Changes { changed: out.clone(), ..Changes::default() };
        for id in self.settle_cells(&changes, false) {
            if !out.contains(&id) {
                out.push(id);
            }
        }
    }

    /// Whether the cells `tx` fills could take a table or the document
    /// past a cell limit, counting every row not read at the most it
    /// can hold. A fill is a text written into a cell that reads as
    /// empty now (each counted, though one may follow another into the
    /// same cell), and each filled cell of a table inserted.
    fn fills_past(&self, tx: &Transaction, drafts: usize) -> bool {
        let mut fills: HashMap<BlockId, usize> = HashMap::new();
        for op in &tx.ops {
            let Op::ReplaceCellText { table, cell, with, .. } = op else { continue };
            let empty = table_of(&self.snapshot, *table).is_none_or(|t| t.cell(*cell).is_none());
            if !with.is_empty() && empty {
                *fills.entry(*table).or_default() += 1;
            }
        }
        let total = fills.values().copied().fold(drafts, usize::saturating_add);
        if total == 0 {
            return false;
        }
        let (most_table, most_document) = (self.limits.table_cells, self.limits.document_cells);
        self.census.most_document().saturating_add(total) > most_document
            || fills.iter().any(|(id, n)| self.census.most(*id).0.saturating_add(*n) > most_table)
    }

    /// What a change named of a table, read again. A cell named in a
    /// row not read yet is left for that row's read, and noted; a row
    /// that comes into the table is read whole.
    pub(super) fn read_named(&mut self, id: BlockId, now: &Table, named: &Named) -> TableRead {
        let Some(handles) = self.handles.get(&id) else { return TableRead::default() };
        let Some(unread) = self.census.unread.get_mut(&id) else {
            return tables::read::named(&handles.meta, now, named, &self.limits, None);
        };
        let mut cells = Vec::new();
        for text in &named.cells {
            match parse_cell_key(text) {
                Some(key) if unread.has(key.row) => {
                    self.census.grew |= unread.note(key);
                }
                _ => cells.push(text.clone()),
            }
        }
        let named = Named { lists: named.lists, cells };
        let read = tables::read::named(&handles.meta, now, &named, &self.limits, Some(unread));
        for row in read.rows.iter().flatten() {
            if !now.has_row(*row) {
                unread.forget(*row);
            }
        }
        read
    }

    /// After a full read, whose tables hold no cell yet: notes every
    /// table's rows, and reads again what was read before. Opening
    /// (`lazy`) leaves the cells of new tables to be read later; any
    /// other full read reads them.
    pub(super) fn read_after(&mut self, old: &editor_model::Document, lazy: bool) {
        let before = std::mem::take(&mut self.census.unread);
        let tables: Vec<BlockId> = self
            .snapshot
            .flat()
            .into_iter()
            .filter(|id| table_of(&self.snapshot, *id).is_some())
            .collect();
        for id in tables {
            let Some(handles) = self.handles.get(&id) else { continue };
            let unread = Unread::scan(&handles.meta);
            // Row and column IDs from elsewhere are never drawn here again.
            for seen in tables::read::listed_ids(&handles.meta).into_iter().chain(unread.ids()) {
                self.ids.observe(BlockId(seen));
            }
            let Some(table) = table_of(&self.snapshot, id) else { continue };
            let rows: Vec<RowId> = match (table_of(old, id).is_some(), before.get(&id)) {
                (true, Some(was)) => unread.rows_in(table).filter(|row| !was.has(*row)).collect(),
                (false, _) if lazy => Vec::new(),
                _ => unread.rows_in(table).collect(),
            };
            self.census.unread.insert(id, unread);
            self.read_unread(id, rows);
        }
    }

    /// The rows not read yet that could change whether a cell read is
    /// held back. The cells are walked in document, row and column
    /// order, counting each row not read as holding as many filled cells
    /// as it holds cell objects: a cell taken even so is taken, and one
    /// with no such row before it is decided; for any other, every row
    /// not read before it is needed.
    pub(super) fn needed(&self) -> Vec<(BlockId, Vec<RowId>)> {
        if self.census.unread.is_empty() {
            return Vec::new();
        }
        let (most_table, most_document) = (self.limits.table_cells, self.limits.document_cells);
        let tables: Vec<BlockId> = self
            .snapshot
            .flat()
            .into_iter()
            .filter(|id| table_of(&self.snapshot, *id).is_some())
            .collect();
        let (mut taken_document, mut maybe_document) = (0usize, 0usize);
        let mut last: Option<(usize, usize)> = None;
        for (place, id) in tables.iter().enumerate() {
            let Some(table) = table_of(&self.snapshot, *id) else { continue };
            let unread = self.census.unread.get(id);
            // The most the rows not read before each row can hold.
            let mut before = Vec::with_capacity(table.rows().len() + 1);
            let mut sum = 0usize;
            before.push(0);
            for row in table.rows() {
                sum = sum.saturating_add(unread.map_or(0, |unread| unread.len_of(*row)));
                before.push(sum);
            }
            let rows: HashMap<RowId, usize> =
                table.rows().iter().enumerate().map(|(at, row)| (*row, at)).collect();
            let mut at: Vec<usize> = table
                .filled_cells()
                .into_iter()
                .filter_map(|(key, _)| rows.get(&key.row).copied())
                .collect();
            if let Some(census) = self.census.tables.get(id) {
                at.extend(census.held.iter().filter_map(|key| rows.get(&key.row).copied()));
            }
            // Within a row the order of columns does not change the
            // count before it.
            at.sort_unstable();
            let mut taken = 0usize;
            for row in at {
                let maybe = before[row];
                let maybe_all = maybe_document.saturating_add(maybe);
                let sure = taken.saturating_add(maybe) < most_table
                    && taken_document.saturating_add(maybe_all) < most_document;
                if !sure && maybe_all == 0 {
                    // Held back, and decided: it counts for nothing.
                    continue;
                }
                if !sure {
                    // Taken or not as the rows before it hold; counted
                    // as taken, so the count stays the most it can be.
                    last = Some((place, row));
                }
                taken += 1;
                taken_document += 1;
            }
            maybe_document = maybe_document.saturating_add(sum);
        }
        let Some((place, row)) = last else { return Vec::new() };
        let mut out = Vec::new();
        for (at, id) in tables[..=place].iter().enumerate() {
            let (Some(table), Some(unread)) =
                (table_of(&self.snapshot, *id), self.census.unread.get(id))
            else {
                continue;
            };
            let upto = if at == place { row } else { table.rows().len() };
            let rows: Vec<RowId> =
                table.rows()[..upto].iter().copied().filter(|row| unread.has(*row)).collect();
            if !rows.is_empty() {
                out.push((*id, rows));
            }
        }
        out
    }

    /// The text of a cell in a row not read yet, read from the replica
    /// and not kept, when no cell of its table can be held back past a
    /// cell limit whatever the rows not read hold; `None` otherwise, and
    /// for a cell held back for what it holds.
    pub(crate) fn unread_text(&self, id: BlockId, cell: CellKey) -> Option<String> {
        let (most_table, most_document) = self.census.most(id);
        if most_table > self.limits.table_cells || most_document > self.limits.document_cells {
            return None;
        }
        let meta = &self.handles.get(&id)?.meta;
        match tables::read::cells(meta, [cell], &self.limits).pop()?.1 {
            CellRead::Text(text) => Some(text.text().to_owned()),
            CellRead::Held => None,
        }
    }
}

/// Adds the tables a read before a transaction changed to what the
/// transaction changed, unless it removed them.
pub(super) fn changed_too(changes: Changes, read: Vec<BlockId>) -> Changes {
    if read.is_empty() {
        return changes;
    }
    let mut tally = Tally::from(changes);
    for id in read {
        if !tally.changes().removed.contains(&id) {
            tally.changed(id);
        }
    }
    tally.into_changes()
}
