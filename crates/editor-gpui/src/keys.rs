// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Enter, the arrows while a menu is open, and the submit policy.

use ui::{Context, Div, InteractiveElement as _, Stateful};

use crate::actions::{ModifiedNewline, MoveDown, MoveUp, Newline, ToggleCollapsed};
use crate::state::{EditorEvent, EditorState};
use crate::view::EditorView;

/// What Enter does in a block of text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SubmitPolicy {
    /// Enter splits the block, as in a document.
    #[default]
    Newline,
    /// Enter sends [`EditorEvent::Submitted`] and changes nothing, as
    /// in a composer or a comment; Shift-Enter splits the block.
    Submit,
}

impl EditorState {
    pub fn submit_policy(&self) -> SubmitPolicy {
        self.submit
    }

    pub fn set_submit_policy(&mut self, policy: SubmitPolicy) {
        self.submit = policy;
    }

    /// Enter: chooses in an open menu, or submits or splits the block
    /// as the submit policy says. `modified` is Shift-Enter, which
    /// always splits.
    pub fn enter(&mut self, modified: bool, cx: &mut Context<Self>) {
        if self.insert_menu().is_some() {
            return self.choose_menu_entry(None, cx);
        }
        if self.submit == SubmitPolicy::Submit && !modified {
            cx.emit(EditorEvent::Submitted);
            return;
        }
        self.newline(cx);
    }
}

impl EditorView {
    /// Answers Enter, Up, Down and the collapse key on the editor.
    pub(crate) fn key_actions(
        &self,
        element: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        element
            .on_action(cx.listener(|this, _: &Newline, _, cx| this.press_enter(false, cx)))
            .on_action(cx.listener(|this, _: &ModifiedNewline, _, cx| this.press_enter(true, cx)))
            .on_action(cx.listener(|this, _: &MoveUp, _, cx| this.move_or_step_menu(false, cx)))
            .on_action(cx.listener(|this, _: &MoveDown, _, cx| this.move_or_step_menu(true, cx)))
            .on_action(cx.listener(|this, _: &ToggleCollapsed, _, cx| {
                this.edit(cx, |s, cx| s.toggle_collapsed(cx))
            }))
    }

    /// Enter in the block menu does the row the arrows moved to; with
    /// none moved to, it closes the menu. Elsewhere it is the state's.
    fn press_enter(&mut self, modified: bool, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        if state.block_menu().is_some() {
            match state.selected_block_action() {
                Some(action) => self.press_block_action(action, cx),
                None => self.edit(cx, |s, cx| s.close_block_menu(cx)),
            }
            return;
        }
        self.edit(cx, |s, cx| s.enter(modified, cx));
    }

    /// Up and Down step through the insert menu or the block menu
    /// while one is open, and move the caret otherwise.
    fn move_or_step_menu(&mut self, down: bool, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        if state.insert_menu().is_some() {
            self.edit(cx, |s, cx| s.step_menu(down, cx));
        } else if state.block_menu().is_some() {
            self.edit(cx, |s, cx| s.step_block_menu(down, cx));
        } else {
            self.move_vertically(down, false, cx);
        }
    }
}
