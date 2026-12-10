// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pasting with the caret or a selection in a table (B41): one table,
//! or text holding a tab, goes in cell by cell; anything else as text
//! in one cell. The table is read whole first, so the paste builds from
//! every cell it may touch (B36).

use editor_commands as cmd;
use editor_model::Document;
use ui::Context;

use crate::state::EditorState;

impl EditorState {
    /// Pastes clipboard text with the selection in a table: a grid when
    /// it holds a tab, otherwise the text read as Markdown. `false` when
    /// the selection is not in a table.
    pub(crate) fn paste_text_in_table(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        if self.selection.table().is_none() {
            return false;
        }
        // Past the paste limit nothing is pasted; checked before the
        // text is split into a grid of cells.
        if text.len() > self.snapshot().limits().paste_bytes {
            return true;
        }
        self.read_selected();
        if let Some(grid) = cmd::tab_grid(text) {
            let doc = self.snapshot();
            let tx = cmd::table_paste_grid(&doc, &self.selection, &grid, self.store.ids());
            self.run(tx, cx);
            return true;
        }
        let doc = self.snapshot();
        let (registry, limits) = (doc.registry().clone(), doc.limits().clone());
        let read =
            editor_formats::from_markdown_with_limits(text, registry, self.store.ids(), limits);
        if let Ok(read) = read {
            self.paste_in_table(&read.doc, cx);
        }
        true
    }

    /// Pastes a fragment with the selection in a table.
    pub(crate) fn paste_in_table(&mut self, fragment: &Document, cx: &mut Context<Self>) {
        self.read_selected();
        let doc = self.snapshot();
        let tx = cmd::table_paste(&doc, &self.selection, fragment, self.store.ids());
        self.run(tx, cx);
    }
}
