// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Growing a selection in and over a table (B37): Shift with an arrow,
//! a word or an edge in a cell's text, and the head moved by a
//! Shift-click or a drag. Inside a cell the text selection grows;
//! where it would leave the cell it becomes the cells from there, and
//! a text selection that starts outside a table takes the table whole.

use editor_commands as cmd;
use editor_commands::Toward;
use editor_model::{
    BlockId, CellKey, Selection, is_grapheme_boundary, next_grapheme, next_word, prev_grapheme,
    prev_word, word_range,
};
use ui::Context;

use crate::cell_drag::CellPress;
use crate::state::EditorState;

/// The ends of a text selection in a cell: its table, cell, anchor and
/// head.
fn cell_ends(selection: &Selection) -> Option<(BlockId, CellKey, usize, usize)> {
    match selection {
        Selection::CellText { table, cell, anchor, head, .. } => {
            Some((*table, *cell, *anchor, *head))
        }
        _ => None,
    }
}

impl EditorState {
    /// Moves the head of a cell's text selection to `to`, keeping its
    /// anchor.
    pub(crate) fn extend_in_cell(&mut self, to: usize, cx: &mut Context<Self>) {
        let Some((table, cell, anchor, _)) = cell_ends(&self.selection) else { return };
        let to = on_grapheme(&self.cell_text(table, cell), to);
        self.select(Selection::cell_range(table, cell, anchor, to), cx);
    }

    /// Grows cells from the selection toward `toward`: the cell's text
    /// selection becomes it and the next cell that way, and selected
    /// cells move their head cell. Stops at the table's edge.
    pub(crate) fn extend_cells(&mut self, toward: Toward, cx: &mut Context<Self>) {
        let doc = self.snapshot();
        if let Some(grown) = cmd::table_extend_cells(&doc, &self.selection, toward) {
            self.select(grown, cx);
        }
    }

    /// Shift-Left and Shift-Right with the selection in a table: a
    /// grapheme of the cell's text, or at its edge the cells from there.
    /// `false` when the selection is not in a table.
    pub(crate) fn extend_in_table(&mut self, forward: bool, cx: &mut Context<Self>) -> bool {
        let toward = if forward { Toward::Right } else { Toward::Left };
        if let Selection::Cells { .. } = self.selection {
            self.extend_cells(toward, cx);
            return true;
        }
        let Some((table, cell, _, head)) = cell_ends(&self.selection) else { return false };
        let text = self.cell_text(table, cell);
        match forward {
            true if head < text.len() => self.extend_in_cell(next_grapheme(&text, head), cx),
            false if head > 0 => self.extend_in_cell(prev_grapheme(&text, head), cx),
            _ => self.extend_cells(toward, cx),
        }
        true
    }

    /// A word more of a cell's text with Shift; at its edge, as
    /// Shift-Left and Shift-Right do. `false` when the selection is not
    /// in a table.
    pub(crate) fn extend_word_in_cell(&mut self, forward: bool, cx: &mut Context<Self>) -> bool {
        let Some((table, cell, _, head)) = cell_ends(&self.selection) else {
            return self.extend_in_table(forward, cx);
        };
        let text = self.cell_text(table, cell);
        let at = head.min(text.len());
        let to = if forward { next_word(&text, at) } else { prev_word(&text, at) };
        if to == at {
            return self.extend_in_table(forward, cx);
        }
        self.extend_in_cell(to, cx);
        true
    }

    /// The selection of a cell's text grown to its start or its end.
    /// `false` when the selection is not a cell's text.
    pub(crate) fn extend_to_cell_edge(&mut self, end: bool, cx: &mut Context<Self>) -> bool {
        let Some((table, cell, ..)) = cell_ends(&self.selection) else {
            return self.selection.table().is_some();
        };
        let to = if end { self.cell_text(table, cell).len() } else { 0 };
        self.extend_in_cell(to, cx);
        true
    }

    /// With cells selected, selects all the text of the anchor cell, which
    /// text typed then replaces. A held-back cell takes no text.
    pub(crate) fn type_over_cells(&mut self, cx: &mut Context<Self>) {
        if self.is_read_only() {
            return;
        }
        let Selection::Cells { table, rows, columns } = &self.selection else { return };
        let (Some(row), Some(column)) = (rows.first(), columns.first()) else { return };
        let (table, cell) = (*table, CellKey::new(*row, *column));
        self.read_cells();
        let doc = self.snapshot();
        if cmd::table_of(&doc, table).is_none_or(|found| found.held_back(cell)) {
            return;
        }
        let len = self.cell_text(table, cell).len();
        self.select(Selection::cell_range(table, cell, 0, len), cx);
    }

    /// A press in a cell: the caret there, or with Shift the selection
    /// grown to it; a second click selects the word there, or the space
    /// between words, and a third the cell's text, as in a paragraph. The
    /// press a drag goes on from, when a single click put a caret in the
    /// cell.
    pub(crate) fn press_cell(
        &mut self,
        (table, cell): (BlockId, CellKey),
        index: Option<usize>,
        shift: bool,
        clicks: usize,
        cx: &mut Context<Self>,
    ) -> Option<CellPress> {
        if shift {
            self.extend_to_cell(table, cell, index, cx);
            return None;
        }
        self.click_cell(table, cell, index, cx);
        let Selection::CellText { table: at, cell: put, head, .. } = self.selection else {
            return None;
        };
        if (at, put) != (table, cell) {
            return None;
        }
        let text = self.cell_text(table, cell);
        let range = match clicks {
            1 => return Some(CellPress { table, cell, offset: head }),
            2 => word_range(&text, head),
            _ => 0..text.len(),
        };
        self.select(Selection::cell_range(table, cell, range.start, range.end), cx);
        None
    }

    /// The head moved to `index` of a cell's text, as a Shift-click or a
    /// drag moves it: in the cell the anchor is in, a text selection
    /// between them; in another cell of the same table, the cells from
    /// the anchor's to that one. A text selection from outside the
    /// table takes the table whole. Anything else puts the caret there.
    pub(crate) fn extend_to_cell(
        &mut self,
        table: BlockId,
        cell: CellKey,
        index: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        let doc = self.snapshot();
        // Where the selection grows from: the anchor's cell, and the
        // anchor's offset when it is a cell's text.
        let from = match &self.selection {
            Selection::CellText { table: at, cell, anchor, .. } if *at == table => {
                Some((*cell, Some(*anchor)))
            }
            Selection::Cells { table: at, rows, columns } if *at == table => {
                rows.first().zip(columns.first()).map(|(r, c)| (CellKey::new(*r, *c), None))
            }
            Selection::Text { .. } => {
                self.extend_over_table(table, cx);
                return;
            }
            _ => None,
        };
        match from {
            Some((from, Some(anchor))) if from == cell => {
                let text = self.cell_text(table, cell);
                let head = on_grapheme(&text, index.unwrap_or(text.len()));
                self.select(Selection::cell_range(table, cell, anchor, head), cx);
            }
            Some((from, _)) => {
                if let Some(cells) = cmd::cells_between(&doc, table, from, cell) {
                    self.select(cells, cx);
                }
            }
            None => self.click_cell(table, cell, index, cx),
        }
    }

    /// A text selection dragged from outside a table over it: its head
    /// goes past the table, which it takes whole (B37).
    pub(crate) fn extend_over_table(&mut self, table: BlockId, cx: &mut Context<Self>) -> bool {
        let Selection::Text { anchor, .. } = self.selection else { return false };
        let doc = self.snapshot();
        match cmd::text_over_table(&doc, anchor, table) {
            Some(over) => {
                self.select(over, cx);
                true
            }
            None => false,
        }
    }

    /// A drag from a press in a cell, back in that cell: its text from
    /// where the press put the caret to `index`.
    pub(crate) fn drag_in_cell(&mut self, press: CellPress, index: usize, cx: &mut Context<Self>) {
        let text = self.cell_text(press.table, press.cell);
        let (anchor, head) = (on_grapheme(&text, press.offset), on_grapheme(&text, index));
        self.select(Selection::cell_range(press.table, press.cell, anchor, head), cx);
    }

    /// A drag that started in a cell and left its table: the table and
    /// the blocks up to `to`, as a block selection.
    pub(crate) fn drag_out_of_table(
        &mut self,
        table: BlockId,
        to: BlockId,
        cx: &mut Context<Self>,
    ) {
        let doc = self.snapshot();
        let order = self.visible_order(&doc);
        if let Some(blocks) = cmd::blocks_between(&doc, &order, table, to) {
            self.select(blocks, cx);
        }
    }
}
/// `at` held to `text` and moved back to a grapheme boundary.
fn on_grapheme(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    if is_grapheme_boundary(text, at) { at } else { prev_grapheme(text, at) }
}
