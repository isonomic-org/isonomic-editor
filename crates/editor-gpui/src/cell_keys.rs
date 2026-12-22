// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The keys of a table (B37) on the state: Tab and Shift-Tab, Left and
//! Right in a cell and at its edges, word and edge motion in a cell's
//! text, the arrows with cells selected, and Left and Right into a table
//! from the blocks beside it. Up and Down, which need the cell's lines,
//! are the view's (`table_motion.rs`).

use editor_commands as cmd;
use editor_commands::Toward;
use editor_model::{
    BlockId, CellKey, Document, InlineText, Selection, Transaction, next_grapheme, next_word,
    prev_grapheme, prev_word,
};
use ui::Context;

use crate::flat::drawn_table;
use crate::state::EditorState;

/// A caret or a range in a cell: its table, cell, anchor and head.
fn in_cell(selection: &Selection) -> Option<(BlockId, CellKey, usize, usize)> {
    match selection {
        Selection::CellText { table, cell, anchor, head, .. } => {
            Some((*table, *cell, *anchor, *head))
        }
        _ => None,
    }
}

/// Whether the table `id` has a cell a caret can go to.
pub(crate) fn has_cells(doc: &Document, id: BlockId) -> bool {
    drawn_table(doc, id)
        .is_some_and(|table| !table.rows().is_empty() && !table.columns().is_empty())
}

impl EditorState {
    /// The text of a cell, empty for an empty cell.
    pub(crate) fn cell_text(&self, table: BlockId, cell: CellKey) -> String {
        let doc = self.snapshot();
        let found = doc.get(table).and_then(|block| block.content.table());
        found.and_then(|found| found.cell(cell)).map_or("", InlineText::text).to_owned()
    }

    /// Runs a key's transaction: one that only selects moves the
    /// selection and makes no undo step.
    pub(crate) fn run_key(&mut self, tx: Option<Transaction>, cx: &mut Context<Self>) -> bool {
        let Some(tx) = tx else { return false };
        if tx.ops.is_empty() {
            let Some(selection) = tx.selection else { return false };
            self.select(selection, cx);
            return true;
        }
        self.run(Some(tx), cx)
    }

    /// Tab and Shift-Tab in a table: to the end of the next or the
    /// previous cell; Tab in the last cell adds a row (one undo step).
    /// `false` when the selection is not in a table.
    pub(crate) fn tab_in_table(&mut self, forward: bool, cx: &mut Context<Self>) -> bool {
        if self.selection.table().is_none() {
            return false;
        }
        let doc = self.snapshot();
        let tx = match forward {
            true => cmd::table_next_cell(&doc, &self.selection, self.store.ids()),
            false => cmd::table_previous_cell(&doc, &self.selection),
        };
        self.run_key(tx, cx);
        // Tab indents nothing inside a table, also where it goes nowhere.
        true
    }

    /// Left and Right with the selection in a table: a grapheme in the
    /// cell's text, or at its edge to the cell before or after, or out of
    /// the table. With cells selected, the cell beside the head cell.
    /// `false` when the selection is not in a table.
    pub(crate) fn horizontally_in_table(&mut self, forward: bool, cx: &mut Context<Self>) -> bool {
        let toward = if forward { Toward::Right } else { Toward::Left };
        let doc = self.snapshot();
        if let Selection::Cells { .. } = self.selection {
            if let Some(next) = cmd::table_step_cells(&doc, &self.selection, toward) {
                self.select(next, cx);
            }
            return true;
        }
        let Some((table, cell, anchor, head)) = in_cell(&self.selection) else { return false };
        // A range collapses to its end that way.
        if anchor != head {
            let to = if forward { anchor.max(head) } else { anchor.min(head) };
            self.select(Selection::cell_caret(table, cell, to), cx);
            return true;
        }
        let text = self.cell_text(table, cell);
        let to = match forward {
            true if head < text.len() => Some(next_grapheme(&text, head)),
            false if head > 0 => Some(prev_grapheme(&text, head)),
            _ => None,
        };
        let next = match to {
            Some(to) => Some(Selection::cell_caret(table, cell, to)),
            None => cmd::table_leave_cell(&doc, &self.selection, toward),
        };
        if let Some(next) = next {
            self.select(next, cx);
        }
        true
    }

    /// A word left or right in a cell's text; at its edge, as Left and
    /// Right do. `false` when the caret is not in a cell.
    pub(crate) fn word_in_cell(&mut self, forward: bool, cx: &mut Context<Self>) -> bool {
        let Some((table, cell, _, head)) = in_cell(&self.selection) else { return false };
        let text = self.cell_text(table, cell);
        let at = head.min(text.len());
        let to = if forward { next_word(&text, at) } else { prev_word(&text, at) };
        if to == at {
            return self.horizontally_in_table(forward, cx);
        }
        self.select(Selection::cell_caret(table, cell, to), cx);
        true
    }

    /// The start or the end of a cell's text, where the view has no
    /// line to aim at. `false` when the caret is not in a cell.
    pub(crate) fn cell_edge(&mut self, end: bool, cx: &mut Context<Self>) -> bool {
        let Some((table, cell, ..)) = in_cell(&self.selection) else { return false };
        let to = if end { self.cell_text(table, cell).len() } else { 0 };
        self.select(Selection::cell_caret(table, cell, to), cx);
        true
    }

    /// Right at the end of the block before a table, or Left at the start
    /// of the block after it: into its first or its last cell. `false`
    /// when no table is that way.
    pub(crate) fn enter_table_beside(&mut self, forward: bool, cx: &mut Context<Self>) -> bool {
        let Selection::Text { anchor, head } = self.selection.clone() else { return false };
        if anchor != head {
            return false;
        }
        let len = self.text_of(head.block).len();
        let at_edge = if forward { head.offset >= len } else { head.offset == 0 };
        if !at_edge {
            return false;
        }
        self.enter_table_from(head.block, forward, cx)
    }

    /// From block `id` into the table met first after or before it, when
    /// no other text is between them.
    pub(crate) fn enter_table_from(
        &mut self,
        id: BlockId,
        forward: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let doc = self.snapshot();
        let Some(table) = self.table_beside(&doc, id, forward) else { return false };
        let toward = if forward { Toward::Right } else { Toward::Left };
        match cmd::table_enter(&doc, table, toward) {
            Some(into) => {
                self.select(into, cx);
                true
            }
            None => false,
        }
    }

    /// The table a caret in `block` meets first going forward or back,
    /// before any other block of text; one in a collapsed toggle is
    /// passed over.
    pub(crate) fn table_beside(
        &self,
        doc: &Document,
        block: BlockId,
        forward: bool,
    ) -> Option<BlockId> {
        let mut at = block;
        loop {
            at = if forward { doc.next_in_order(at)? } else { doc.prev_in_order(at)? };
            if self.is_hidden(doc, at) {
                continue;
            }
            if has_cells(doc, at) {
                return Some(at);
            }
            if doc.edits_text(at) {
                return None;
            }
        }
    }
}
