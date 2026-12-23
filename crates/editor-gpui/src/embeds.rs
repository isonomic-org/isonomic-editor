// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Embed blocks: something another engine holds, shown in the document.

use editor_commands as cmd;
use editor_model::Embed;
use ui::Context;

use crate::state::EditorState;

impl EditorState {
    /// Puts `embed` in at the selection (`editor_commands::insert_embed`).
    /// `false`, with nothing changed, when it is refused, or the editor is
    /// read-only or compact.
    pub fn insert_embed(&mut self, embed: &Embed, cx: &mut Context<Self>) -> bool {
        let doc = self.snapshot();
        let tx = cmd::insert_embed(&doc, &self.selection, embed, self.store.ids());
        self.run(tx.filter(|tx| self.offers_tx(tx)), cx)
    }
}
