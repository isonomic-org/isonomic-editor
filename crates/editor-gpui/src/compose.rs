// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text the platform's input method is still composing.

use std::ops::Range;

use editor_commands as cmd;
use editor_model::{
    Affinity, BlockId, CellKey, InlineText, Position, Selection, is_grapheme_boundary,
    next_grapheme, prev_grapheme,
};
use editor_store::Anchor;
use ui::Context;

use crate::state::EditorState;

/// The text the platform's input goes to: a block's, or a table
/// cell's (B38). A composition is confined to one of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Spot {
    Block(BlockId),
    Cell(BlockId, CellKey),
}

/// Marked text: where it starts, held as an anchor so that edits from
/// elsewhere before it move it along, and the text itself. Marked text
/// can start inside a grapheme (a composed accent joins the letter
/// before it), where no anchor can be taken: the anchor is then at the
/// start of that grapheme and `lead` is how far into it the text starts.
pub(crate) struct Composing {
    start: Anchor,
    lead: usize,
    text: String,
    /// What the input method has selected in the marked text, such as
    /// the clause being converted, from the marked text's start. It is
    /// not the editor's selection: that stays a caret at its end, so
    /// nothing is drawn or offered as for selected text.
    selected: Option<Range<usize>>,
}

impl EditorState {
    /// The text the head is in, the head's offset in it, and the
    /// anchor's when it is in the same text.
    pub(crate) fn head_spot(&self) -> Option<(Spot, usize, usize)> {
        match &self.selection {
            Selection::Text { anchor, head } => {
                let from = if anchor.block == head.block { anchor.offset } else { head.offset };
                Some((Spot::Block(head.block), head.offset, from))
            }
            Selection::CellText { table, cell, anchor, head, .. } => {
                Some((Spot::Cell(*table, *cell), *head, *anchor))
            }
            _ => None,
        }
    }

    /// The text of a block or of a cell; empty when it is gone.
    pub(crate) fn spot_text(&self, spot: Spot) -> String {
        match spot {
            Spot::Block(id) => self.text_of(id),
            Spot::Cell(table, cell) => {
                let doc = self.snapshot();
                let found = doc.get(table).and_then(|block| block.content.table());
                found.and_then(|found| found.cell(cell)).map_or("", InlineText::text).to_owned()
            }
        }
    }

    /// Selects `start..end` of the text of `spot`.
    pub(crate) fn select_in(
        &mut self,
        spot: Spot,
        start: usize,
        end: usize,
        cx: &mut Context<Self>,
    ) {
        let selection = match spot {
            Spot::Block(id) => Selection::range(id, start, end),
            Spot::Cell(table, cell) => Selection::cell_range(table, cell, start, end),
        };
        self.select(selection, cx);
    }

    /// Where the marked text is, and its byte range there, or `None`
    /// when nothing is composed or the marked text is no longer there as
    /// it was put in (another replica changed it, or its block or cell
    /// went).
    pub(crate) fn composing(&self) -> Option<(Spot, Range<usize>)> {
        let composing = self.composing.as_ref()?;
        let (spot, start) = match composing.start.cell() {
            Some(_) => {
                let at = self.store.resolve_cell(&composing.start)?;
                (Spot::Cell(at.table, at.cell), at.offset)
            }
            None => {
                let at = self.store.resolve(&composing.start)?;
                (Spot::Block(at.block), at.offset)
            }
        };
        let whole = self.spot_text(spot);
        // An edit that joins the start into the grapheme before it moves
        // the resolved start back to that grapheme's start; the marked
        // text is then further on, still inside that grapheme.
        let last = next_grapheme(&whole, start);
        (start..=last).filter(|at| whole.is_char_boundary(*at)).find_map(|at| {
            let from = at.checked_add(composing.lead)?;
            let end = from.checked_add(composing.text.len())?;
            (whole.get(from..end) == Some(composing.text.as_str())).then_some((spot, from..end))
        })
    }

    /// Marks `text` at `start` of the text of `spot` as being composed,
    /// if it is there.
    pub(crate) fn mark(&mut self, spot: Spot, start: usize, text: &str) {
        let whole = self.spot_text(spot);
        let there = whole.get(start..start + text.len());
        let at =
            if is_grapheme_boundary(&whole, start) { start } else { prev_grapheme(&whole, start) };
        let anchor = match spot {
            Spot::Block(block) => self.store.anchor(Position::new(block, at)),
            Spot::Cell(table, cell) => self.store.cell_anchor(table, cell, at, Affinity::After),
        };
        self.composing =
            (!text.is_empty() && there == Some(text)).then_some(anchor).flatten().map(|anchor| {
                Composing { start: anchor, lead: start - at, text: text.to_owned(), selected: None }
            });
    }

    /// Notes what the input method selected in the marked text,
    /// `from..to` of the text the marked text is in, and puts the caret
    /// at `to`.
    pub(crate) fn select_marked(
        &mut self,
        spot: Spot,
        from: usize,
        to: usize,
        cx: &mut Context<Self>,
    ) {
        let Some((at, range)) = self.composing().filter(|(at, _)| *at == spot) else {
            return;
        };
        let (from, to) = (from.clamp(range.start, range.end), to.clamp(range.start, range.end));
        self.select_in(at, to, to, cx);
        if let Some(composing) = self.composing.as_mut() {
            composing.selected = Some(from - range.start..to - range.start);
        }
    }

    /// What the input method selected in the marked text, in the text
    /// the marked text is in.
    pub(crate) fn marked_selection(&self) -> Option<(Spot, Range<usize>)> {
        let (spot, range) = self.composing()?;
        let selected = self.composing.as_ref()?.selected.clone()?;
        let end = (range.start + selected.end).min(range.end);
        Some((spot, (range.start + selected.start).min(end)..end))
    }

    /// Ends the composition and returns the text that was marked.
    pub(crate) fn unmark(&mut self) -> Option<String> {
        let there = self.composing().is_some();
        self.composing.take().filter(|_| there).map(|composing| composing.text)
    }

    /// Puts in text the input method is composing. Unlike
    /// [`EditorState::insert_text`], no input rule fires and no menu
    /// opens: marked text is not typed yet. Marks armed for the next
    /// typed text stay armed for every update, until the commit.
    pub(crate) fn insert_marked(&mut self, text: &str, cx: &mut Context<Self>) {
        let doc = self.snapshot();
        let marks = self.pending.clone();
        self.run(cmd::insert_text(&doc, &self.selection, text, marks), cx);
    }

    /// After text is typed or committed: lets an input rule fire, or
    /// opens the insert menu.
    pub(crate) fn typed(&mut self, text: &str, cx: &mut Context<Self>) {
        let doc = self.snapshot();
        let rules = self.specs.rules();
        let rule = cmd::input_rule_with(&doc, &self.selection, self.store.ids(), rules);
        self.run(rule.filter(|tx| self.offers_tx(tx)), cx);
        self.open_menu_if_triggered(text, cx);
        self.open_mention_if_triggered(text, cx);
    }
}
