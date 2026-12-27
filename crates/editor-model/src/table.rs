// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The content of a table block (B32): an ordered list of rows, an
//! ordered list of columns with their settings, and the text of the
//! cells, keyed by row and column. Rows and columns are not blocks and
//! a cell holds one inline text, never blocks.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::hash::Hash;
use std::sync::Arc;

use crate::{ColumnId, InlineText, RowId};

/// A cell's place: its row and its column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[non_exhaustive]
pub struct CellKey {
    pub row: RowId,
    pub column: ColumnId,
}

impl CellKey {
    pub fn new(row: RowId, column: ColumnId) -> Self {
        Self { row, column }
    }
}

/// How a column's cells are aligned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Align {
    Left,
    Center,
    Right,
}

/// The narrowest and widest a column may be set, in multiples of the
/// root text size.
pub const COLUMN_WIDTHS: std::ops::RangeInclusive<f64> = 2.0..=60.0;

/// A column and its settings. `width` is in multiples of the root text
/// size, from 2 to 60; absent means the view decides. `align` absent
/// follows the text direction.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Column {
    pub id: ColumnId,
    pub width: Option<f64>,
    pub align: Option<Align>,
}

impl Column {
    pub fn new(id: ColumnId) -> Self {
        Self { id, width: None, align: None }
    }

    pub fn width(mut self, width: f64) -> Self {
        self.width = Some(width);
        self
    }

    pub fn align(mut self, align: Align) -> Self {
        self.align = Some(align);
        self
    }

    /// Whether every setting is in range.
    pub fn fits(&self) -> bool {
        self.width.is_none_or(width_fits)
    }
}

/// Whether `width` is a column width that may be set.
pub fn width_fits(width: f64) -> bool {
    COLUMN_WIDTHS.contains(&width)
}

/// One setting of a column, set by `Op::SetColumn`; `None` clears it.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum ColumnSetting {
    Width(Option<f64>),
    Align(Option<Align>),
}

/// The table a block is inserted with. Built with [`TableDraft::new`]
/// and [`TableDraft::cell`].
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct TableDraft {
    pub rows: Vec<RowId>,
    pub columns: Vec<Column>,
    pub cells: Vec<(CellKey, InlineText)>,
}

impl TableDraft {
    pub fn new(rows: Vec<RowId>, columns: Vec<Column>) -> Self {
        Self { rows, columns, cells: Vec::new() }
    }

    pub fn cell(mut self, key: CellKey, text: InlineText) -> Self {
        self.cells.push((key, text));
        self
    }

    /// The cells whose text is not empty.
    pub fn filled(&self) -> usize {
        self.cells.iter().filter(|(_, text)| !text.is_empty()).count()
    }
}

thread_local! {
    static STEPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Counts `n` rows, columns or cells walked by work whose cost grows
/// with a table.
pub(crate) fn walked(n: usize) {
    STEPS.with(|steps| steps.set(steps.get().saturating_add(n as u64)));
}

/// How many rows, columns and cells table code has walked on this
/// thread so far: for tests that check what an edit costs does not
/// grow with the table it is made in.
#[doc(hidden)]
pub fn table_steps() -> u64 {
    STEPS.with(std::cell::Cell::get)
}

/// How many pieces a large table's cells and its row revisions are
/// split into. A snapshot shares every piece with the one it was cloned
/// from and an edit copies only the piece it touches.
const SHARDS: usize = 256;

/// The entries a map holds in one piece before it is split into
/// [`SHARDS`]. A small table keeps one piece, so it costs about what its
/// entries need; copying that piece on an edit stays cheap.
const SPLIT_AT: usize = 512;

/// What spreads a key over the pieces.
pub(crate) trait Spread {
    fn spread(&self) -> u64;
}

impl Spread for RowId {
    fn spread(&self) -> u64 {
        (self.0 ^ (self.0 >> 64)) as u64
    }
}

impl Spread for CellKey {
    fn spread(&self) -> u64 {
        self.row.spread() ^ self.column.0.rotate_left(32) as u64 ^ (self.column.0 >> 64) as u64
    }
}

/// A map split into shared pieces: none until the first entry comes
/// in, one while it is small, [`SHARDS`] once it holds [`SPLIT_AT`].
#[derive(Clone)]
pub(crate) struct Shards<K, V> {
    shards: Vec<Arc<HashMap<K, V>>>,
    len: usize,
}

impl<K: Spread + Hash + Eq + Clone, V: Clone> Shards<K, V> {
    pub fn new() -> Self {
        Self { shards: Vec::new(), len: 0 }
    }

    /// The piece `key` goes in, of `pieces`.
    fn piece(key: &K, pieces: usize) -> usize {
        if pieces <= 1 {
            return 0;
        }
        (key.spread().wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 56) as usize % pieces
    }

    fn at(&self, key: &K) -> usize {
        Self::piece(key, self.shards.len())
    }

    /// Spreads the entries of the one piece over [`SHARDS`].
    fn split(&mut self) {
        let mut pieces: Vec<HashMap<K, V>> = (0..SHARDS).map(|_| HashMap::new()).collect();
        for shard in self.shards.drain(..) {
            let entries = Arc::try_unwrap(shard).unwrap_or_else(|shared| (*shared).clone());
            for (key, value) in entries {
                pieces[Self::piece(&key, SHARDS)].insert(key, value);
            }
        }
        self.shards = pieces.into_iter().map(Arc::new).collect();
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        self.shards.get(self.at(key)).and_then(|shard| shard.get(key))
    }

    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        let at = self.at(key);
        let shard = self.shards.get_mut(at)?;
        if !shard.contains_key(key) {
            return None;
        }
        Arc::make_mut(shard).get_mut(key)
    }

    pub fn insert(&mut self, key: K, value: V) {
        if self.shards.is_empty() {
            self.shards.push(Arc::default());
        } else if self.shards.len() == 1 && self.len >= SPLIT_AT {
            self.split();
        }
        let at = self.at(&key);
        if Arc::make_mut(&mut self.shards[at]).insert(key, value).is_none() {
            self.len += 1;
        }
    }

    pub fn remove(&mut self, key: &K) -> Option<V> {
        let at = self.at(key);
        let shard = self.shards.get_mut(at)?;
        if !shard.contains_key(key) {
            return None;
        }
        self.len -= 1;
        Arc::make_mut(shard).remove(key)
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.shards.iter().flat_map(|shard| shard.iter())
    }
}

/// A filled cell: its text and the revision it last changed at.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Cell {
    pub text: InlineText,
    pub rev: u64,
}

/// A table block's rows, columns and cells. Cloning is cheap: the
/// lists and the cells sit in shared pieces, so a snapshot after a
/// keystroke in a cell copies one piece.
///
/// Every row and column ID is listed once; every cell held names a
/// listed row and a listed column and has text. An empty table, with
/// no rows or no columns, is valid.
#[derive(Clone)]
pub struct Table {
    pub(crate) rows: Arc<Vec<RowId>>,
    pub(crate) columns: Arc<Vec<Column>>,
    /// The listed rows and the revision each last changed at.
    pub(crate) row_revs: Shards<RowId, u64>,
    pub(crate) cells: Shards<CellKey, Arc<Cell>>,
    pub(crate) held: Arc<HashSet<CellKey>>,
    /// The limit the store found the table past, one only it sees
    /// (B35): rows or columns left out, cell objects, or a cell held
    /// past its limits as another replica left it.
    pub(crate) flag: Option<&'static str>,
}

impl Default for Table {
    fn default() -> Self {
        Self::new()
    }
}

impl Table {
    /// A table with no rows and no columns.
    pub fn new() -> Self {
        Self {
            rows: Arc::default(),
            columns: Arc::default(),
            row_revs: Shards::new(),
            cells: Shards::new(),
            held: Arc::default(),
            flag: None,
        }
    }

    /// The rows, in order.
    pub fn rows(&self) -> &[RowId] {
        &self.rows
    }

    /// The columns, in order.
    pub fn columns(&self) -> &[Column] {
        &self.columns
    }

    pub fn has_row(&self, row: RowId) -> bool {
        self.row_revs.get(&row).is_some()
    }

    pub fn column(&self, id: ColumnId) -> Option<&Column> {
        self.columns.iter().find(|column| column.id == id)
    }

    pub fn row_index(&self, row: RowId) -> Option<usize> {
        if !self.has_row(row) {
            return None;
        }
        self.rows.iter().position(|at| *at == row)
    }

    pub fn column_index(&self, id: ColumnId) -> Option<usize> {
        self.columns.iter().position(|column| column.id == id)
    }

    /// Whether the key names a listed row and a listed column.
    pub fn has_cell(&self, key: CellKey) -> bool {
        self.has_row(key.row) && self.column(key.column).is_some()
    }

    /// A cell's text; `None` for an empty cell.
    pub fn cell(&self, key: CellKey) -> Option<&InlineText> {
        self.cells.get(&key).map(|cell| &cell.text)
    }

    /// Changes when the cell's text does; 0 for an empty cell.
    #[doc(hidden)]
    pub fn revision(&self, key: CellKey) -> u64 {
        self.cells.get(&key).map_or(0, |cell| cell.rev)
    }

    /// Changes when any of the row's cells does; 0 for a row that is
    /// not listed.
    #[doc(hidden)]
    pub fn row_revision(&self, row: RowId) -> u64 {
        self.row_revs.get(&row).copied().unwrap_or(0)
    }

    /// How many cells have text.
    pub fn filled(&self) -> usize {
        self.cells.len()
    }

    /// Whether the cell's text is held back, past a cell limit (B35):
    /// it reads as empty and takes no edit.
    #[doc(hidden)]
    pub fn held_back(&self, key: CellKey) -> bool {
        self.held.contains(&key)
    }

    /// The limit the store flagged the table past, one it alone sees:
    /// rows or columns its replica holds past the limit, the cell
    /// objects it holds, or a cell held past its limits as another
    /// replica left it (B35).
    #[doc(hidden)]
    pub fn flag(&self) -> Option<&'static str> {
        self.flag
    }

    /// The filled cells, in table order: row by row, then column by
    /// column.
    pub fn filled_cells(&self) -> Vec<(CellKey, &InlineText)> {
        walked(self.rows.len() + self.columns.len() + self.cells.len());
        let rows: HashMap<RowId, usize> =
            self.rows.iter().enumerate().map(|(at, row)| (*row, at)).collect();
        let columns: HashMap<ColumnId, usize> =
            self.columns.iter().enumerate().map(|(at, column)| (column.id, at)).collect();
        let mut out: Vec<(CellKey, &InlineText)> =
            self.cells.iter().map(|(key, cell)| (*key, &cell.text)).collect();
        out.sort_by_key(|(key, _)| (rows.get(&key.row), columns.get(&key.column)));
        out
    }

    /// The draft that inserts this table again, with the same IDs.
    #[doc(hidden)]
    pub fn to_draft(&self) -> TableDraft {
        let cells = self.filled_cells().into_iter().map(|(key, text)| (key, text.clone()));
        TableDraft {
            rows: self.rows.to_vec(),
            columns: self.columns.to_vec(),
            cells: cells.collect(),
        }
    }
}

impl PartialEq for Table {
    /// Two tables are equal when they show the same: their revisions
    /// do not count.
    fn eq(&self, other: &Self) -> bool {
        if std::ptr::eq(self, other) {
            return true;
        }
        walked(self.rows.len() + self.columns.len() + self.cells.len());
        self.rows == other.rows
            && self.columns == other.columns
            && self.held == other.held
            && self.flag == other.flag
            && self.cells.len() == other.cells.len()
            && self.cells.iter().all(|(key, cell)| other.cell(*key) == Some(&cell.text))
    }
}

impl fmt::Debug for Table {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Table")
            .field("rows", &self.rows)
            .field("columns", &self.columns)
            .field("cells", &self.filled_cells())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::{RowId, SHARDS, SPLIT_AT, Shards};

    #[test]
    fn a_map_keeps_one_piece_until_it_splits_and_loses_nothing() {
        let mut map: Shards<RowId, u64> = Shards::new();
        assert!(map.shards.is_empty());
        let count = SPLIT_AT * 3;
        for n in 0..count as u128 {
            map.insert(RowId(n * 7919), n as u64);
            let pieces = if (n as usize) < SPLIT_AT { 1 } else { SHARDS };
            assert_eq!(map.shards.len(), pieces, "after {} entries", n + 1);
        }
        let copy = map.clone();
        assert_eq!(map.len(), count);
        for n in 0..count as u128 {
            assert_eq!(map.get(&RowId(n * 7919)), Some(&(n as u64)));
        }
        for n in (0..count as u128).step_by(2) {
            assert_eq!(map.remove(&RowId(n * 7919)), Some(n as u64));
        }
        assert_eq!(map.len(), count / 2);
        assert_eq!(map.iter().count(), count / 2);
        assert_eq!(copy.len(), count, "a clone keeps its entries");
        assert_eq!(copy.get(&RowId(0)), Some(&0));
    }
}
