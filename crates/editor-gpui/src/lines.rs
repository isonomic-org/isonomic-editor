// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Deleting to the start or the end of the line as it is drawn.

use ui::{Context, Div, InteractiveElement as _, Stateful};

use crate::EditorView;
use crate::actions::{DeleteToLineEnd, DeleteToLineStart};

impl EditorView {
    /// Deletes from the caret to the start (or, with `end`, the end) of
    /// its line as it is drawn, as one undo step. A selection is
    /// deleted as it is. At the line's edge it deletes as Backspace or
    /// Delete would, so at a block's start it joins the block above.
    pub fn delete_to_line_edge(&mut self, end: bool, cx: &mut Context<Self>) {
        if self.state.read(cx).selection().is_caret() {
            self.move_to_line_edge(end, true, cx);
        }
        self.state.update(cx, |state, cx| match end {
            true => state.delete(false, cx),
            false => state.backspace(false, cx),
        });
    }

    /// Answers the line deletes on the editor's element.
    pub(crate) fn line_actions(
        &self,
        element: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        element
            .on_action(
                cx.listener(|this, _: &DeleteToLineStart, _, cx| {
                    this.delete_to_line_edge(false, cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &DeleteToLineEnd, _, cx| this.delete_to_line_edge(true, cx)),
            )
    }
}
