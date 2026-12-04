// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Copy, cut and paste through the platform clipboard. What is copied
//! is Markdown; paste reads it back as Markdown, and paste as plain
//! text reads it as it is.

use ui::{ClipboardItem, Context, Div, InteractiveElement as _, Stateful};

use crate::EditorView;
use crate::actions::{Copy, Cut, Paste, PastePlain};

impl EditorView {
    /// Answers the clipboard actions on the editor's element.
    pub(crate) fn clipboard_actions(
        &self,
        element: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        element
            .on_action(cx.listener(|this, _: &Copy, _, cx| {
                if let Some(text) = this.state.read(cx).copy() {
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                }
            }))
            .on_action(cx.listener(|this, _: &Cut, _, cx| {
                if let Some(text) = this.state.update(cx, |state, cx| state.cut(cx)) {
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                }
            }))
            .on_action(cx.listener(|this, _: &Paste, _, cx| {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    this.state.update(cx, |state, cx| state.paste(&text, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &PastePlain, _, cx| {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    this.state.update(cx, |state, cx| state.paste_plain(&text, cx));
                }
            }))
    }
}
