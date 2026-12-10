// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Places in document order, for find to step through matches in blocks
//! and cells, and the reading of the table rows find steps over that
//! are not read yet (B36).

use std::collections::HashMap;

use editor_commands::{self as cmd, Found, FoundIn};
use editor_model::{BlockId, CellKey, ColumnId, Document, RowId, Selection};

use crate::EditorState;

/// A place in document order: the block's place in the document, the
/// cell's row and column in its table (none in a block's text), and an
/// offset in the text. The offset is doubled and one added, so that
/// [`Spot::before`] lies between an offset and the one before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Spot {
    place: usize,
    row: usize,
    column: usize,
    at: usize,
}

impl Spot {
    /// Before anything in the document.
    pub const START: Self = Self { place: 0, row: 0, column: 0, at: 0 };
    /// After everything in the document.
    pub const END: Self = Self { place: usize::MAX, row: 0, column: 0, at: 0 };

    /// Just before this place, after everything before it.
    pub fn before(self) -> Self {
        Self { at: self.at.saturating_sub(1), ..self }
    }
}

/// Where blocks and cells lie in a document, worked out as asked for.
pub(crate) struct Order<'a> {
    doc: &'a Document,
    flat: Vec<BlockId>,
    places: HashMap<BlockId, usize>,
    tables: HashMap<BlockId, Places>,
}

/// A table's rows and columns, each with its place.
type Places = (HashMap<RowId, usize>, HashMap<ColumnId, usize>);

impl<'a> Order<'a> {
    pub fn new(doc: &'a Document) -> Self {
        let flat = doc.flat();
        let places = flat.iter().enumerate().map(|(at, id)| (*id, at)).collect();
        Self { doc, flat, places, tables: HashMap::new() }
    }

    fn place(&self, id: BlockId) -> usize {
        self.places.get(&id).copied().unwrap_or(usize::MAX)
    }

    /// A cell's row and column in its table.
    fn cell(&mut self, table: BlockId, cell: CellKey) -> (usize, usize) {
        let doc = self.doc;
        let (rows, columns) = self.tables.entry(table).or_insert_with(|| {
            let Some(found) = cmd::table_of(doc, table) else { return Default::default() };
            let rows = found.rows().iter().enumerate().map(|(at, row)| (*row, at)).collect();
            let columns = found.columns().iter().enumerate();
            (rows, columns.map(|(at, column)| (column.id, at)).collect())
        });
        let row = rows.get(&cell.row).copied().unwrap_or(usize::MAX);
        (row, columns.get(&cell.column).copied().unwrap_or(usize::MAX))
    }

    fn spot(&mut self, at: FoundIn, offset: usize) -> Spot {
        let at_offset = offset.saturating_mul(2).saturating_add(1);
        match at {
            FoundIn::Block(id) => Spot { place: self.place(id), row: 0, column: 0, at: at_offset },
            FoundIn::Cell { table, cell } => {
                let (row, column) = self.cell(table, cell);
                Spot { place: self.place(table), row, column, at: at_offset }
            }
        }
    }

    /// Where a match starts.
    pub fn of_found(&mut self, (at, range): &Found) -> Spot {
        self.spot(*at, range.start)
    }

    /// Where a selection starts: the start of a text selection, the
    /// anchor cell of selected cells, or the first of selected blocks.
    pub fn of_selection(&mut self, selection: &Selection) -> Option<Spot> {
        match selection {
            Selection::Text { .. } => {
                let (id, range) = cmd::selection_ranges(self.doc, selection).into_iter().next()?;
                Some(self.spot(FoundIn::Block(id), range.start))
            }
            Selection::CellText { table, cell, anchor, head, .. } => {
                Some(self.spot(FoundIn::Cell { table: *table, cell: *cell }, *anchor.min(head)))
            }
            Selection::Cells { table, rows, columns } => {
                // The first selected cell in table order: the lists name
                // the anchor's row and column first, not the top left.
                let (any_row, any_column) = (*rows.first()?, *columns.first()?);
                let row =
                    rows.iter().map(|row| self.cell(*table, CellKey::new(*row, any_column)).0);
                let row = row.min()?;
                let columns =
                    columns.iter().map(|c| self.cell(*table, CellKey::new(any_row, *c)).1);
                let column = columns.min()?;
                Some(Spot { place: self.place(*table), row, column, at: 1 })
            }
            Selection::Blocks(blocks) => {
                let first = blocks.iter().map(|id| self.place(*id)).min()?;
                Some(Spot { place: first, row: 0, column: 0, at: 1 })
            }
            _ => None,
        }
    }

    /// The table rows from `from` to `to`, both included, that are not
    /// read yet, in document order, each with what reading it costs:
    /// about one cell object per column.
    fn pending(&self, state: &EditorState, from: Spot, to: Spot) -> Vec<(BlockId, RowId, usize)> {
        let store = state.store();
        let mut out = Vec::new();
        if from > to || from.place >= self.flat.len() {
            return out;
        }
        let last = to.place.min(self.flat.len() - 1);
        for (place, id) in self.flat.iter().enumerate().take(last + 1).skip(from.place) {
            if !store.table_pending(*id) {
                continue;
            }
            let Some(table) = cmd::table_of(self.doc, *id) else { continue };
            let rows = table.rows();
            let start = if place == from.place { from.row.min(rows.len()) } else { 0 };
            let end = match place == to.place {
                true => to.row.saturating_add(1).min(rows.len()),
                false => rows.len(),
            };
            let cost = table.columns().len().max(1);
            let wanted =
                rows[start..end.max(start)].iter().filter(|row| store.row_pending(*id, **row));
            out.extend(wanted.map(|row| (*id, *row, cost)));
        }
        out
    }
}

impl EditorState {
    /// Reads table rows not read yet that find steps over going from
    /// `from` to the match at `to`, forward or back, round the end of
    /// the document when the match lies the other way or there is none:
    /// the nearest first, about `budget` cell objects of them, at least
    /// one row. Whether anything was read; once nothing is, no row
    /// between them is left to read.
    pub(crate) fn read_toward(
        &mut self,
        order: &mut Order,
        (from, to): (Spot, Option<Spot>),
        forward: bool,
        budget: usize,
    ) -> bool {
        if !self.store.pending() {
            return false;
        }
        // The stretches find walks over, in the order it walks them.
        let spans = match (to, forward) {
            (Some(to), true) if to > from => vec![(from, to)],
            (Some(to), false) if to < from => vec![(to, from)],
            (to, true) => vec![(from, Spot::END), (Spot::START, to.unwrap_or(from))],
            (to, false) => vec![(Spot::START, from), (to.unwrap_or(from), Spot::END)],
        };
        let mut wanted: Vec<(BlockId, RowId, usize)> = Vec::new();
        for (a, b) in spans {
            let mut rows = order.pending(self, a, b);
            if !forward {
                rows.reverse();
            }
            wanted.extend(rows);
        }
        let mut spent = 0usize;
        let mut slice: Vec<(BlockId, Vec<RowId>)> = Vec::new();
        for (table, row, cost) in wanted {
            if spent > 0 && spent.saturating_add(cost) > budget {
                break;
            }
            spent = spent.saturating_add(cost);
            match slice.last_mut() {
                Some((at, rows)) if *at == table => rows.push(row),
                _ => slice.push((table, vec![row])),
            }
        }
        if slice.is_empty() {
            return false;
        }
        for (table, rows) in slice {
            self.store.read_rows(table, &rows);
        }
        self.settle();
        true
    }
}
