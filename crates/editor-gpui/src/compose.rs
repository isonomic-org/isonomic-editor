// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text the platform's input method is still composing.

use std::ops::Range;

use editor_commands as cmd;
use editor_model::{BlockId, Position, is_grapheme_boundary, next_grapheme, prev_grapheme};
use editor_store::Anchor;
use ui::Context;

use crate::state::EditorState;

/// Marked text: where it starts, held as an anchor so that edits from
/// elsewhere before it move it along, and the text itself. Marked text
/// can start inside a grapheme (a composed accent joins the letter
/// before it), where no anchor can be taken: the anchor is then at the
/// start of that grapheme and `lead` is how far into it the text starts.
pub(crate) struct Composing {
    start: Anchor,
    lead: usize,
    text: String,
}

impl EditorState {
    /// The block and byte range of the marked text, or `None` when
    /// nothing is composed or the marked text is no longer there as it
    /// was put in (another replica changed it, or its block went).
    pub(crate) fn composing(&self) -> Option<(BlockId, Range<usize>)> {
        let composing = self.composing.as_ref()?;
        let start = self.store.resolve(&composing.start)?;
        let doc = self.store.snapshot();
        let whole = doc.get(start.block)?.content.text();
        // An edit that joins the start into the grapheme before it moves
        // the resolved start back to that grapheme's start; the marked
        // text is then further on, still inside that grapheme.
        let last = next_grapheme(whole, start.offset);
        (start.offset..=last).filter(|at| whole.is_char_boundary(*at)).find_map(|at| {
            let from = at.checked_add(composing.lead)?;
            let end = from.checked_add(composing.text.len())?;
            (whole.get(from..end) == Some(composing.text.as_str()))
                .then_some((start.block, from..end))
        })
    }

    /// Marks `text` at `start` of `block` as being composed, if it is
    /// there.
    pub(crate) fn mark(&mut self, block: BlockId, start: usize, text: &str) {
        let doc = self.store.snapshot();
        let whole = doc.get(block).map(|b| b.content.text()).unwrap_or_default();
        let there = whole.get(start..start + text.len());
        let at =
            if is_grapheme_boundary(whole, start) { start } else { prev_grapheme(whole, start) };
        self.composing = (!text.is_empty() && there == Some(text))
            .then(|| self.store.anchor(Position::new(block, at)))
            .flatten()
            .map(|anchor| Composing { start: anchor, lead: start - at, text: text.to_owned() });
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
