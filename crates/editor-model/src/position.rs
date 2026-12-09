// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{BlockId, CellKey, ColumnId, RowId};

/// Which side a position leans to when it sits on a wrap or run edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Affinity {
    Before,
    #[default]
    After,
}

/// A place in a block's text. Offsets are UTF-8 bytes on grapheme
/// boundaries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Position {
    pub block: BlockId,
    pub offset: usize,
    pub affinity: Affinity,
}

impl Position {
    pub fn new(block: BlockId, offset: usize) -> Self {
        Self { block, offset, affinity: Affinity::After }
    }

    /// The same place, on the side `affinity` says.
    pub fn with_affinity(mut self, affinity: Affinity) -> Self {
        self.affinity = affinity;
        self
    }
}

/// What is selected in a document view.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Selection {
    /// A text range, which may span blocks. Collapsed when both ends
    /// are equal.
    Text { anchor: Position, head: Position },
    /// Whole blocks.
    Blocks(Vec<BlockId>),
    /// Whole table cells, by ID so the selection survives reordering:
    /// every cell where a listed row crosses a listed column. The first
    /// row and column listed are the anchor cell's, the last the
    /// head's; the others are in table order.
    Cells { table: BlockId, rows: Vec<RowId>, columns: Vec<ColumnId> },
    /// A caret or a text range inside one table cell. Offsets are UTF-8
    /// bytes on grapheme boundaries of the cell's text; `affinity` is
    /// the head's. A text selection in a table never leaves its cell.
    CellText { table: BlockId, cell: CellKey, anchor: usize, head: usize, affinity: Affinity },
}

impl Selection {
    pub fn caret(block: BlockId, offset: usize) -> Self {
        let at = Position::new(block, offset);
        Self::Text { anchor: at, head: at }
    }

    pub fn range(block: BlockId, start: usize, end: usize) -> Self {
        Self::Text { anchor: Position::new(block, start), head: Position::new(block, end) }
    }

    /// A caret at `offset` of a cell's text.
    pub fn cell_caret(table: BlockId, cell: CellKey, offset: usize) -> Self {
        Self::cell_range(table, cell, offset, offset)
    }

    /// A range of a cell's text, from `anchor` to `head`.
    pub fn cell_range(table: BlockId, cell: CellKey, anchor: usize, head: usize) -> Self {
        Self::CellText { table, cell, anchor, head, affinity: Affinity::After }
    }

    /// One whole cell.
    pub fn cell(table: BlockId, cell: CellKey) -> Self {
        Self::Cells { table, rows: vec![cell.row], columns: vec![cell.column] }
    }

    /// Whether the selection is a caret, in a block's text or a cell's.
    pub fn is_caret(&self) -> bool {
        match self {
            Self::Text { anchor, head } => {
                anchor.block == head.block && anchor.offset == head.offset
            }
            Self::CellText { anchor, head, .. } => anchor == head,
            _ => false,
        }
    }

    /// The table a selection of cells or of a cell's text is in.
    pub fn table(&self) -> Option<BlockId> {
        match self {
            Self::Cells { table, .. } | Self::CellText { table, .. } => Some(*table),
            _ => None,
        }
    }

    /// The moving end of a text selection in blocks. A cell's text has
    /// no [`Position`]: `None` there.
    pub fn head(&self) -> Option<Position> {
        match self {
            Self::Text { head, .. } => Some(*head),
            _ => None,
        }
    }
}
