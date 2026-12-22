// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Moving the selection through the document itself: by character, by
//! word, by block and to the edges. Movement that depends on what is
//! on screen (visual lines, the pointer) is the view's.

use editor_commands as cmd;
use editor_commands::Toward;
use editor_model::{
    BlockId, Document, Position, Selection, next_grapheme, next_word, prev_grapheme, prev_word,
    word_range,
};
use ui::Context;

use crate::compose::Spot;
use crate::state::EditorState;

impl EditorState {
    /// The nearest drawn block with text before or after `id` in
    /// document order.
    fn neighbour(&self, doc: &Document, id: BlockId, forward: bool) -> Option<BlockId> {
        let mut at = id;
        loop {
            at = if forward { doc.next_in_order(at)? } else { doc.prev_in_order(at)? };
            if doc.edits_text(at) && !self.is_hidden(doc, at) {
                return Some(at);
            }
        }
    }

    /// Moves one grapheme left or right, crossing into the next block
    /// at an edge. Without `extend`, a range collapses to its end in
    /// that direction.
    pub fn move_horizontally(&mut self, forward: bool, extend: bool, cx: &mut Context<Self>) {
        if !extend
            && (self.horizontally_in_table(forward, cx) || self.enter_table_beside(forward, cx))
        {
            return;
        }
        if extend && self.extend_in_table(forward, cx) {
            return;
        }
        let doc = self.snapshot();
        let Selection::Text { anchor, head } = self.selection.clone() else { return };
        if !extend && anchor != head {
            let forward_order = doc.path(anchor.block) < doc.path(head.block)
                || (anchor.block == head.block && anchor.offset <= head.offset);
            let to = if forward == forward_order { head } else { anchor };
            return self.move_head(to, false, cx);
        }
        let text = self.text_of(head.block);
        let to = if forward && head.offset < text.len() {
            Position::new(head.block, next_grapheme(&text, head.offset))
        } else if !forward && head.offset > 0 {
            Position::new(head.block, prev_grapheme(&text, head.offset))
        } else {
            return self.move_out_of_block(&doc, head.block, forward, extend, cx);
        };
        self.move_head(to, extend, cx);
    }

    /// Moves the head from block `id` to the start of the text after it,
    /// or the end of the text before.
    fn move_out_of_block(
        &mut self,
        doc: &Document,
        id: BlockId,
        forward: bool,
        extend: bool,
        cx: &mut Context<Self>,
    ) {
        let to = match self.neighbour(doc, id, forward) {
            Some(next) if forward => Position::new(next, 0),
            Some(prev) => Position::new(prev, self.text_of(prev).len()),
            None => return,
        };
        self.move_head(to, extend, cx);
    }

    /// Moves the head off the edge of its text on screen: out of a cell
    /// to the cell beside it to the `right` or left, out of a block to
    /// the text read next (`forward`) or before.
    pub(crate) fn leave_text(
        &mut self,
        spot: Spot,
        right: bool,
        forward: bool,
        extend: bool,
        cx: &mut Context<Self>,
    ) {
        let doc = self.snapshot();
        match spot {
            Spot::Cell(table, cell) => {
                let toward = if right { Toward::Right } else { Toward::Left };
                // Tables run left to right: the cell to the right is the
                // next one, which is left from the end of the text.
                let end = if right { self.spot_text(spot).len() } else { 0 };
                let from = Selection::cell_caret(table, cell, end);
                let next = match extend {
                    true => cmd::table_extend_cells(&doc, &from, toward),
                    false => cmd::table_leave_cell(&doc, &from, toward),
                };
                if let Some(next) = next {
                    self.select(next, cx);
                }
            }
            Spot::Block(id) => {
                if extend || !self.enter_table_from(id, forward, cx) {
                    self.move_out_of_block(&doc, id, forward, extend, cx);
                }
            }
        }
    }

    /// Moves the head to the start of the next block with text, or
    /// the end of the previous one. At the document's edge it moves to
    /// the edge of the block it is in.
    pub fn move_by_block(&mut self, down: bool, extend: bool, cx: &mut Context<Self>) {
        let Some(head) = self.head() else { return };
        let doc = self.snapshot();
        let mut at = head.block;
        let to = loop {
            let next = if down { doc.next_in_order(at) } else { doc.prev_in_order(at) };
            let Some(next) = next else {
                let offset = if down { self.text_of(head.block).len() } else { 0 };
                break Position::new(head.block, offset);
            };
            at = next;
            if doc.get(at).is_some_and(|block| block.content.has_text())
                && !self.is_hidden(&doc, at)
            {
                let offset = if down { 0 } else { self.text_of(at).len() };
                break Position::new(at, offset);
            }
        };
        self.move_head(to, extend, cx);
    }

    /// Moves to the start or the end of the block's text.
    pub fn move_to_edge(&mut self, end: bool, extend: bool, cx: &mut Context<Self>) {
        if !extend && self.cell_edge(end, cx) {
            return;
        }
        if extend && self.extend_to_cell_edge(end, cx) {
            return;
        }
        let Some(head) = self.head() else { return };
        let offset = if end { self.text_of(head.block).len() } else { 0 };
        self.move_head(Position::new(head.block, offset), extend, cx);
    }

    /// Moves to the start of the word before the head or the end of
    /// the word after it, crossing into the next block at an edge.
    pub fn move_by_word(&mut self, forward: bool, extend: bool, cx: &mut Context<Self>) {
        if !extend && self.word_in_cell(forward, cx) {
            return;
        }
        if extend && self.extend_word_in_cell(forward, cx) {
            return;
        }
        let Some(head) = self.head() else { return };
        let text = self.text_of(head.block);
        let at = head.offset.min(text.len());
        let to = if forward { next_word(&text, at) } else { prev_word(&text, at) };
        if to == at {
            return self.move_horizontally(forward, extend, cx);
        }
        self.move_head(Position::new(head.block, to), extend, cx);
    }

    /// Moves to the start of the first block with text, or the end of
    /// the last one.
    pub fn move_to_document_edge(&mut self, end: bool, extend: bool, cx: &mut Context<Self>) {
        let doc = self.snapshot();
        let order = self.visible_order(&doc);
        let has_text = |id: &&BlockId| doc.edits_text(**id);
        let edge =
            if end { order.iter().rev().find(has_text) } else { order.iter().find(has_text) };
        let Some(id) = edge.copied() else { return };
        let offset = if end { self.text_of(id).len() } else { 0 };
        self.move_head(Position::new(id, offset), extend, cx);
    }

    /// Selects the word at a position, or the white space or
    /// punctuation between words there.
    pub fn select_word_at(&mut self, at: Position, cx: &mut Context<Self>) {
        let range = word_range(&self.text_of(at.block), at.offset);
        self.select(Selection::range(at.block, range.start, range.end), cx);
    }

    /// Selects all the text of the block at a position.
    pub fn select_block_at(&mut self, at: Position, cx: &mut Context<Self>) {
        let end = self.text_of(at.block).len();
        self.select(Selection::range(at.block, 0, end), cx);
    }
}
