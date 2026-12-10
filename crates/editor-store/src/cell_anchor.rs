// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Anchors in a table cell's text (B33). A cell anchor holds the
//! table's block ID, the cell's key and a position marker in the
//! cell's replicated text, so it follows edits in the cell, local and
//! remote, and moves of the cell's row and column, which change no
//! cell. While the row or the column is out of its list the anchor
//! resolves to `None`; when it comes back, the anchor resolves again.

use std::borrow::Cow;

use editor_model::{Affinity, BlockId, CellKey, InlineText, is_grapheme_boundary, prev_grapheme};
use loro::cursor::Side;
use loro::{ContainerID, ContainerTrait as _, ContainerType};

use crate::anchor::byte_of;
use crate::tables::{CELLS, Slot, cell_key, cells_of, slot};
use crate::{Anchor, Store};

/// Where a cell anchor points: a byte offset on a grapheme boundary of
/// the text of a cell of a table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CellPosition {
    pub table: BlockId,
    pub cell: CellKey,
    pub offset: usize,
    pub affinity: Affinity,
}

impl Store {
    /// An anchor at `offset` in the text of `cell` of the table
    /// `table`. `None` when the block is gone or is not a table, the
    /// cell's row or column is not in its list, the cell is held back
    /// (B35), or the offset is not a grapheme boundary of the cell's
    /// text. An empty cell's text is empty, so only offset 0 is in it.
    pub fn cell_anchor(
        &self,
        table: BlockId,
        cell: CellKey,
        offset: usize,
        affinity: Affinity,
    ) -> Option<Anchor> {
        let text = self.cell_text(table, cell)?;
        let text = text.as_ref();
        if !is_grapheme_boundary(text, offset) {
            return None;
        }
        let chars = text.get(..offset)?.chars().count();
        let cells = cells_of(&self.handles.get(&table)?.meta);
        let cursor = match cells.map(|cells| slot(&cells, &cell_key(cell))) {
            Some(Slot::Text(held)) => held.get_cursor(chars, Side::Middle),
            // A cell whose text was never made: only its start.
            Some(Slot::Empty) | None if offset == 0 => None,
            _ => return None,
        };
        Some(Anchor {
            block: table,
            cell: Some(cell),
            cursor,
            affinity,
            offset,
            text: String::new(),
            next: None,
        })
    }

    /// Where a cell anchor points now: the same cell, wherever its row
    /// and column have moved, at the place its marker is in the cell's
    /// text, moved back to the start of a grapheme when an edit joined
    /// the text around it into one. `None` for an anchor in a block's
    /// own text, when the table is gone, while the cell's row or column
    /// is out of its list, and while the cell is held back.
    pub fn resolve_cell(&self, anchor: &Anchor) -> Option<CellPosition> {
        let cell = anchor.cell?;
        let text = self.cell_text(anchor.block, cell)?;
        let text = text.as_ref();
        let chars = match &anchor.cursor {
            Some(cursor) => self.doc.get_cursor_pos(cursor).ok()?.current.pos,
            None => 0,
        };
        Some(CellPosition {
            table: anchor.block,
            cell,
            offset: on_grapheme(text, byte_of(text, chars)),
            affinity: anchor.affinity,
        })
    }

    /// A cell's text as the document reads it: empty for an empty cell;
    /// `None` when the table or the cell is not in the document, or the
    /// cell is held back. A cell whose row is not read yet (B36) is read
    /// from the replica when no count can hold it back, and is `None`
    /// until its row is read otherwise.
    pub(crate) fn cell_text(&self, id: BlockId, cell: CellKey) -> Option<Cow<'_, str>> {
        let table = self.snapshot.get(id)?.content.table()?;
        if !table.has_cell(cell) || table.held_back(cell) {
            return None;
        }
        if !self.row_pending(id, cell.row) {
            return Some(Cow::Borrowed(table.cell(cell).map_or("", InlineText::text)));
        }
        self.unread_text(id, cell).map(Cow::Owned)
    }

    /// The ID of the text object of `cell` of the table `table`, which
    /// the replication library derives from the table's map and the
    /// cell's key, whether the object was made yet or not.
    pub(crate) fn cell_text_id(&self, table: BlockId, cell: CellKey) -> Option<ContainerID> {
        let meta = self.handles.get(&table)?.meta.id();
        let cells = ContainerID::new_mergeable(&meta, CELLS, ContainerType::Map);
        Some(ContainerID::new_mergeable(&cells, &cell_key(cell), ContainerType::Text))
    }
}

/// The offset, moved back to the start of its grapheme when it is
/// inside one.
pub(crate) fn on_grapheme(text: &str, offset: usize) -> usize {
    if is_grapheme_boundary(text, offset) { offset } else { prev_grapheme(text, offset) }
}
