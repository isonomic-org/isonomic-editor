// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashSet;
use std::ops::Range;

use crate::{
    BlockDraft, BlockId, BlockKind, CellKey, Column, ColumnId, ColumnSetting, Document, IdSource,
    InlineText, Mark, MarkKind, PropValue, RowId, Selection,
};

/// Produces the repairs a document needs after a change. It must be
/// deterministic and return nothing for a valid document.
pub type Normalizer = Box<dyn FnMut(&Document, &Changes, &mut dyn IdSource) -> Vec<Op> + Send>;

/// The primitive operations. Every edit is a list of these.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// Inserts a block under `parent` (the root when `None`).
    InsertBlock {
        parent: Option<BlockId>,
        index: usize,
        block: BlockDraft,
    },
    /// Removes a block and everything under it.
    RemoveBlock {
        id: BlockId,
    },
    /// Moves a block. `index` counts the destination's children after
    /// the block has left its old place.
    MoveBlock {
        id: BlockId,
        parent: Option<BlockId>,
        index: usize,
    },
    SetKind {
        id: BlockId,
        kind: BlockKind,
    },
    /// Sets a property, or clears it with `None`.
    SetProp {
        id: BlockId,
        key: String,
        value: Option<PropValue>,
    },
    /// Sets a tune, or clears it with `None`.
    SetTune {
        id: BlockId,
        key: String,
        value: Option<PropValue>,
    },
    ReplaceText {
        id: BlockId,
        range: Range<usize>,
        with: InlineText,
    },
    AddMark {
        id: BlockId,
        range: Range<usize>,
        mark: Mark,
    },
    RemoveMark {
        id: BlockId,
        range: Range<usize>,
        kind: MarkKind,
    },
    /// Inserts a row into a table's list of rows. It has no cells yet.
    InsertRow {
        table: BlockId,
        index: usize,
        row: RowId,
    },
    /// Removes a row and its cells from a table.
    RemoveRow {
        table: BlockId,
        row: RowId,
    },
    /// Moves a row. `index` counts the rows after the row has left.
    MoveRow {
        table: BlockId,
        row: RowId,
        index: usize,
    },
    InsertColumn {
        table: BlockId,
        index: usize,
        column: Column,
    },
    RemoveColumn {
        table: BlockId,
        column: ColumnId,
    },
    /// Moves a column. `index` counts the columns after the column has
    /// left.
    MoveColumn {
        table: BlockId,
        column: ColumnId,
        index: usize,
    },
    /// Sets one setting of a column, or clears it.
    SetColumn {
        table: BlockId,
        column: ColumnId,
        set: ColumnSetting,
    },
    /// Replaces a range of a cell's text. Offsets are UTF-8 bytes on
    /// grapheme boundaries of the cell's text; an empty cell's text is
    /// empty.
    ReplaceCellText {
        table: BlockId,
        cell: CellKey,
        range: Range<usize>,
        with: InlineText,
    },
    AddCellMark {
        table: BlockId,
        cell: CellKey,
        range: Range<usize>,
        mark: Mark,
    },
    RemoveCellMark {
        table: BlockId,
        cell: CellKey,
        range: Range<usize>,
        kind: MarkKind,
    },
}

impl Op {
    /// The block the operation edits, creates, moves or removes.
    pub fn target(&self) -> BlockId {
        match self {
            Self::InsertBlock { block, .. } => block.id,
            Self::RemoveBlock { id }
            | Self::MoveBlock { id, .. }
            | Self::SetKind { id, .. }
            | Self::SetProp { id, .. }
            | Self::SetTune { id, .. }
            | Self::ReplaceText { id, .. }
            | Self::AddMark { id, .. }
            | Self::RemoveMark { id, .. } => *id,
            Self::InsertRow { table, .. }
            | Self::RemoveRow { table, .. }
            | Self::MoveRow { table, .. }
            | Self::InsertColumn { table, .. }
            | Self::RemoveColumn { table, .. }
            | Self::MoveColumn { table, .. }
            | Self::SetColumn { table, .. }
            | Self::ReplaceCellText { table, .. }
            | Self::AddCellMark { table, .. }
            | Self::RemoveCellMark { table, .. } => *table,
        }
    }

    /// Whether the operation edits a table's rows, columns or cells.
    pub fn is_table_edit(&self) -> bool {
        self.cell().is_some() || self.changes_lists() || matches!(self, Self::SetColumn { .. })
    }

    /// Whether the operation changes a table's list of rows or of
    /// columns.
    pub fn changes_lists(&self) -> bool {
        matches!(
            self,
            Self::InsertRow { .. }
                | Self::RemoveRow { .. }
                | Self::MoveRow { .. }
                | Self::InsertColumn { .. }
                | Self::RemoveColumn { .. }
                | Self::MoveColumn { .. }
        )
    }

    /// The cell whose text the operation edits.
    pub fn cell(&self) -> Option<CellKey> {
        match self {
            Self::ReplaceCellText { cell, .. }
            | Self::AddCellMark { cell, .. }
            | Self::RemoveCellMark { cell, .. } => Some(*cell),
            _ => None,
        }
    }
}

/// What a transaction is for. Undo groups steps by intent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Intent {
    Typing,
    Delete,
    Paste,
    Command,
    InputRule,
    Agent,
}

/// An atomic edit: operations plus the selection to show afterwards.
#[derive(Clone, Debug, PartialEq)]
pub struct Transaction {
    pub ops: Vec<Op>,
    pub selection: Option<Selection>,
    pub intent: Intent,
}

impl Transaction {
    pub fn new(intent: Intent) -> Self {
        Self { ops: Vec::new(), selection: None, intent }
    }

    pub fn op(mut self, op: Op) -> Self {
        self.ops.push(op);
        self
    }

    pub fn select(mut self, selection: Selection) -> Self {
        self.selection = Some(selection);
        self
    }
}

/// What one transaction, undo or remote update changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub added: Vec<BlockId>,
    pub removed: Vec<BlockId>,
    pub moved: Vec<BlockId>,
    /// Blocks whose type, properties, tunes or text changed, and
    /// tables whose rows, columns, column settings or cells changed.
    pub changed: Vec<BlockId>,
    /// For each block in `changed` whose text differs, in the order of
    /// `changed`, one span of its
    /// new text that covers everything that changed in it: the text
    /// before the span and the text after it are as they were. The
    /// ends are grapheme boundaries, and an empty span is where text
    /// was only taken out. Added and removed blocks are not listed.
    /// Filled in by the store for transactions, undo, redo and merges.
    pub text: Vec<(BlockId, Range<usize>)>,
    /// For each changed cell of a table, one span of its new text, as
    /// `text` has for a block's own text. Filled in by the store.
    pub cells: Vec<(BlockId, CellKey, Range<usize>)>,
    /// The tables whose list of rows or of columns changed, in the
    /// order they first changed.
    pub rows: Vec<BlockId>,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty()
            && self.removed.is_empty()
            && self.moved.is_empty()
            && self.changed.is_empty()
            && self.text.is_empty()
            && self.cells.is_empty()
            && self.rows.is_empty()
    }

    /// Records one applied operation.
    pub fn record(&mut self, op: &Op) {
        let id = op.target();
        let list = match op {
            Op::InsertBlock { .. } => &mut self.added,
            Op::RemoveBlock { .. } => &mut self.removed,
            Op::MoveBlock { .. } => &mut self.moved,
            _ => &mut self.changed,
        };
        if !list.contains(&id) {
            list.push(id);
        }
        if op.changes_lists() && !self.rows.contains(&id) {
            self.rows.push(id);
        }
    }

    /// Records applied operations in order, as [`Changes::record`] does
    /// for each, in time linear in what is recorded.
    pub fn record_all<'a>(&mut self, ops: impl IntoIterator<Item = &'a Op>) {
        let mut seen: HashSet<(u8, BlockId)> = HashSet::new();
        for (list, ids) in
            [&self.added, &self.removed, &self.moved, &self.changed, &self.rows].iter().enumerate()
        {
            seen.extend(ids.iter().map(|id| (list as u8, *id)));
        }
        for op in ops {
            let id = op.target();
            let (place, list) = match op {
                Op::InsertBlock { .. } => (0, &mut self.added),
                Op::RemoveBlock { .. } => (1, &mut self.removed),
                Op::MoveBlock { .. } => (2, &mut self.moved),
                _ => (3, &mut self.changed),
            };
            if seen.insert((place, id)) {
                list.push(id);
            }
            if op.changes_lists() && seen.insert((4, id)) {
                self.rows.push(id);
            }
        }
    }

    /// Every block still present that the change touched.
    pub fn touched(&self) -> impl Iterator<Item = BlockId> + '_ {
        self.added.iter().chain(&self.moved).chain(&self.changed).copied()
    }
}
