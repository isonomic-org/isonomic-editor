// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Enter, Escape and the arrows where they do more than move the
//! caret: in a menu, over a block selection and through the format
//! toolbar. And the submit policy.

use editor_commands as cmd;
use editor_model::{Affinity, Selection};
use ui::{App, Context, Div, InteractiveElement as _, Stateful, Window};

use crate::actions::{
    FocusToolbar, ModifiedNewline, Newline, OpenBlockMenu, OpenColumnMenu, OpenRowMenu,
    ToggleCollapsed,
};
use crate::colors::TEXT_COLORS;
use crate::state::{EditorEvent, EditorState};
use crate::table_menu::TableLines;
use crate::toolbar::{FORMAT_BUTTONS, FormatButton};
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
        if self.mention_shown() {
            self.choose_mention(None, cx);
            return;
        }
        // Shift-Enter in a cell is a line break in its text (B37).
        if modified && matches!(self.selection, editor_model::Selection::CellText { .. }) {
            return self.insert_text("\n", cx);
        }
        if self.submit == SubmitPolicy::Submit && !modified {
            cx.emit(EditorEvent::Submitted);
            return;
        }
        if !modified
            && let Selection::Blocks(ids) = &self.selection
            && ids.len() == 1
        {
            return self.back_to_text(ids[0], cx);
        }
        self.newline(cx);
    }

    /// Escape: closes a menu, then the search, then lifts a text
    /// selection to the blocks it touches.
    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        if self.cancel_block_drag(cx) {
            return;
        }
        if self.mention_shown() {
            return self.close_mention(cx);
        }
        let menus = self.insert_menu().is_some() || self.block_menu().is_some();
        if menus || self.language_picker().is_some() || self.icon_picker().is_some() {
            self.close_menu(cx);
            self.close_block_menu(cx);
            self.close_language_picker(cx);
            self.close_icon_picker(cx);
        } else if self.found().is_some() {
            self.end_find(cx);
        } else if let Some(lifted) = cmd::lift_selection(&self.snapshot(), &self.selection) {
            self.select(lifted, cx);
        }
    }

    /// Up and Down over a block selection: the block above or below,
    /// or with `extend` the selection's head moved by a block, which
    /// grows it or, back towards where it started, shrinks it. `false` when the
    /// selection is not of blocks.
    pub fn step_block_selection(
        &mut self,
        down: bool,
        extend: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        if !matches!(self.selection, Selection::Blocks(_)) {
            return false;
        }
        let doc = self.snapshot();
        let order = self.visible_order(&doc);
        let range = self.block_range;
        if let Some((stepped, range)) =
            cmd::step_blocks(&doc, &order, &self.selection, range, down, extend)
        {
            self.block_range = Some(range);
            self.select(stepped, cx);
        }
        true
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
            .on_action(
                cx.listener(|this, _: &Newline, window, cx| this.press_enter(false, window, cx)),
            )
            .on_action(cx.listener(|this, _: &ModifiedNewline, window, cx| {
                this.press_enter(true, window, cx)
            }))
            .on_action(cx.listener(|this, _: &FocusToolbar, _, cx| this.focus_toolbar(cx)))
            .on_action(
                cx.listener(|this, _: &OpenBlockMenu, _, cx| this.open_block_menu_by_keys(cx)),
            )
            .on_action(cx.listener(|this, _: &OpenRowMenu, _, cx| {
                this.table_menu_by_keys(TableLines::Rows, cx)
            }))
            .on_action(cx.listener(|this, _: &OpenColumnMenu, _, cx| {
                this.table_menu_by_keys(TableLines::Columns, cx)
            }))
            .on_action(cx.listener(|this, _: &ToggleCollapsed, _, cx| {
                this.edit(cx, |s, cx| s.toggle_collapsed(cx))
            }))
    }

    /// Enter presses the toolbar button or swatch the keys moved to.
    /// In the block menu it does the row the arrows moved to, and with
    /// none moved to it closes the menu. Elsewhere it is the state's.
    fn press_enter(&mut self, modified: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (toolbar, palette) = {
            let frame = self.frame.borrow();
            (frame.toolbar_focus, frame.palette_focus)
        };
        if let Some(at) = palette {
            self.frame.borrow_mut().palette_focus = None;
            let color = at.checked_sub(1).and_then(|at| TEXT_COLORS.get(at).copied());
            return self.press_color(color, cx);
        }
        if let Some((button, _)) = toolbar.and_then(|at| FORMAT_BUTTONS.get(at)) {
            self.press_format_button(*button, window, cx);
            if *button == FormatButton::Color && self.color_palette_open() {
                self.frame.borrow_mut().palette_focus = Some(0);
            }
            return cx.notify();
        }
        let state = self.state.read(cx);
        if state.language_picker().is_some() || state.icon_picker().is_some() {
            self.edit(cx, |s, cx| {
                s.choose_picker_focus(cx);
            });
            return;
        }
        if state.block_menu().is_some() {
            match state.selected_block_action() {
                Some(action) => self.press_block_action(action, cx),
                None => self.edit(cx, |s, cx| s.close_block_menu(cx)),
            }
            return;
        }
        let entered = !modified
            && (self.enter_embed(window, cx)
                || self.enter_button(cx)
                || self.enter_selected(window, cx));
        if entered {
            return;
        }
        self.edit(cx, |s, cx| s.enter(modified, cx));
    }

    /// Gives the keys to the format toolbar while it shows: Left and
    /// Right move through its buttons, Enter presses one, Escape gives
    /// the keys back to the text.
    pub fn focus_toolbar(&mut self, cx: &mut Context<Self>) {
        let mut frame = self.frame.borrow_mut();
        if frame.toolbar.is_some() {
            frame.toolbar_focus = Some(0);
            cx.notify();
        }
    }

    /// The toolbar button the keys are on, while the toolbar has them.
    pub fn toolbar_focus(&self) -> Option<FormatButton> {
        let at = self.frame.borrow().toolbar_focus?;
        FORMAT_BUTTONS.get(at).map(|(button, _)| *button)
    }

    /// Left and Right: through the row of colors or the toolbar while
    /// it has the keys, round at the ends; otherwise the caret's.
    pub(crate) fn left_right(&mut self, forward: bool, cx: &mut Context<Self>) {
        let step = |at: usize, count: usize| match forward {
            true => (at + 1) % count,
            false => (at + count - 1) % count,
        };
        {
            let mut frame = self.frame.borrow_mut();
            if let Some(at) = frame.palette_focus {
                frame.palette_focus = Some(step(at, TEXT_COLORS.len() + 1));
                return cx.notify();
            }
            if let Some(at) = frame.toolbar_focus {
                frame.toolbar_focus = Some(step(at, FORMAT_BUTTONS.len()));
                return cx.notify();
            }
        }
        if self.step_picker(forward, cx) {
            return;
        }
        self.move_on_screen(forward, false, cx);
    }

    /// The side of its offset the caret is drawn on.
    fn caret_side(&self, cx: &App) -> Affinity {
        match self.upstream.as_ref() == Some(self.state.read(cx).selection()) {
            true => Affinity::Before,
            false => Affinity::After,
        }
    }

    /// Whether Left or Right takes the caret out of its block's text, and
    /// if so whether to what is read next.
    pub(crate) fn way_out(&self, right: bool, cx: &App) -> Option<bool> {
        let row = self.head_row(cx);
        self.state.read(cx).way_out(right, self.caret_side(cx), row, cx)
    }

    /// Left and Right, with Shift when `extend`: over the character drawn
    /// there. Where two directions meet the caret stays beside the
    /// character it went over.
    pub(crate) fn move_on_screen(&mut self, right: bool, extend: bool, cx: &mut Context<Self>) {
        let side = self.caret_side(cx);
        let row = self.head_row(cx);
        let mut to = Affinity::After;
        self.edit(cx, |s, cx| to = s.move_visually(right, extend, side, row, cx));
        let before = to == Affinity::Before;
        self.upstream = before.then(|| self.state.read(cx).selection().clone());
    }

    /// Escape closes the row of colors, then gives the toolbar's keys
    /// back, before it does what it does in the text.
    pub(crate) fn cancel(&mut self, cx: &mut Context<Self>) {
        if self.cancel_table_drag(cx) {
            return;
        }
        self.grabbing = false;
        {
            let mut frame = self.frame.borrow_mut();
            if frame.palette_focus.take().is_some() {
                frame.palette_open = false;
                return cx.notify();
            }
            if frame.toolbar_focus.take().is_some() {
                return cx.notify();
            }
        }
        self.edit(cx, |s, cx| s.cancel(cx));
    }

    /// Up and Down step through the insert menu or the block menu
    /// while one is open, and move the caret otherwise.
    pub(crate) fn move_or_step_menu(&mut self, down: bool, cx: &mut Context<Self>) {
        if self.step_picker(down, cx) {
            return;
        }
        let state = self.state.read(cx);
        if state.mention_shown() {
            self.edit(cx, |s, cx| s.step_mention(down, cx));
        } else if state.insert_menu().is_some() {
            self.edit(cx, |s, cx| s.step_menu(down, cx));
        } else if state.block_menu().is_some() {
            self.edit(cx, |s, cx| s.step_block_menu(down, cx));
        } else {
            self.move_vertically(down, false, cx);
        }
    }
}
