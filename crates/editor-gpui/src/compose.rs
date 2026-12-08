// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text the platform's input method is still composing.

use std::ops::Range;

use editor_commands as cmd;
use editor_model::{BlockId, Position};
use editor_store::Anchor;
use ui::Context;

use crate::state::EditorState;

/// Marked text: where it starts, held as an anchor so that edits from
/// elsewhere before it move it along, and the text itself.
pub(crate) struct Composing {
    start: Anchor,
    text: String,
}

impl EditorState {
    /// The block and byte range of the marked text, or `None` when
    /// nothing is composed or the marked text is no longer there as it
    /// was put in (another replica changed it, or its block went).
    pub(crate) fn composing(&self) -> Option<(BlockId, Range<usize>)> {
        let composing = self.composing.as_ref()?;
        let start = self.store.resolve(&composing.start)?;
        let end = start.offset + composing.text.len();
        let doc = self.store.snapshot();
        let there = doc.get(start.block)?.content.text().get(start.offset..end);
        (there == Some(composing.text.as_str())).then_some((start.block, start.offset..end))
    }

    /// Marks `text` at `start` of `block` as being composed, if it is
    /// there.
    pub(crate) fn mark(&mut self, block: BlockId, start: usize, text: &str) {
        let doc = self.store.snapshot();
        let there = doc.get(block).and_then(|b| b.content.text().get(start..start + text.len()));
        self.composing = (!text.is_empty() && there == Some(text))
            .then(|| self.store.anchor(Position::new(block, start)))
            .flatten()
            .map(|start| Composing { start, text: text.to_owned() });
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
        let rule = cmd::input_rule(&doc, &self.selection, self.store.ids());
        self.run(rule.filter(|tx| self.offers_tx(tx)), cx);
        self.open_menu_if_triggered(text, cx);
    }
}
