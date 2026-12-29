// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The keys in a code block's list of languages and a callout's list of
//! icons: the arrows move through the choices, round at the ends, Enter
//! takes the one they are on and Escape closes the list. The block menu
//! opens either list, and a key opens the block menu.

use editor_model::{BlockId, Selection};
use ui::Context;

use crate::callout::{CALLOUT_ICONS, callout_icon};
use crate::code::{CODE_LANGUAGES, code_language};
use crate::state::EditorState;
use crate::view::EditorView;

impl EditorState {
    /// The choice the keys are on in the open list of languages or of
    /// icons, by its place in [`CODE_LANGUAGES`] or [`CALLOUT_ICONS`].
    pub fn picker_focus(&self) -> Option<usize> {
        self.picker_focus.filter(|_| self.language_picker.is_some() || self.icon_picker.is_some())
    }

    /// Where the keys start in a newly opened list: on the block's own
    /// language or icon.
    pub(crate) fn focus_current_choice(&mut self) {
        let doc = self.snapshot();
        self.picker_focus = if let Some(block) = self.language_picker.and_then(|id| doc.get(id)) {
            let current = code_language(block);
            CODE_LANGUAGES.iter().position(|(_, name)| *name == current).or(Some(0))
        } else if let Some(block) = self.icon_picker.and_then(|id| doc.get(id)) {
            let current = callout_icon(block);
            CALLOUT_ICONS.iter().position(|icon| *icon == current).or(Some(0))
        } else {
            None
        };
    }

    /// Opens a code block's list of languages (`language`) or a
    /// callout's list of icons, with the keys on its current choice.
    pub fn open_picker(&mut self, id: BlockId, language: bool, cx: &mut Context<Self>) -> bool {
        self.close_language_picker(cx);
        self.close_icon_picker(cx);
        match language {
            true => self.toggle_language_picker(id, cx),
            false => self.toggle_icon_picker(id, cx),
        }
        let open = self.language_picker.is_some() || self.icon_picker.is_some();
        if open {
            self.announce(match language {
                true => "Languages",
                false => "Icons",
            });
        }
        open
    }

    /// Moves the keys to the next choice, or the one before, round at
    /// the ends. `false` when no list is open.
    pub fn step_picker(&mut self, forward: bool, cx: &mut Context<Self>) -> bool {
        let count = match (self.language_picker, self.icon_picker) {
            (Some(_), _) => CODE_LANGUAGES.len(),
            (None, Some(_)) => CALLOUT_ICONS.len(),
            (None, None) => return false,
        };
        let at = self.picker_focus.unwrap_or(0).min(count - 1);
        let at = if forward { (at + 1) % count } else { (at + count - 1) % count };
        self.picker_focus = Some(at);
        let said = match self.language_picker {
            Some(_) => CODE_LANGUAGES[at].0.to_owned(),
            None => CALLOUT_ICONS[at].to_owned(),
        };
        self.announce(said);
        cx.notify();
        true
    }

    /// Takes the choice the keys are on, as a press would. `false` when
    /// no list is open.
    pub fn choose_picker_focus(&mut self, cx: &mut Context<Self>) -> bool {
        let at = self.picker_focus.unwrap_or(0);
        if let Some(id) = self.language_picker {
            let name = CODE_LANGUAGES.get(at).map_or("", |(_, name)| *name);
            self.set_code_language(id, name, cx);
            self.back_to_text(id, cx);
            return true;
        }
        if let Some(id) = self.icon_picker {
            let icon = CALLOUT_ICONS.get(at).copied().unwrap_or(CALLOUT_ICONS[0]);
            self.set_callout_icon(id, icon, cx);
            self.back_to_text(id, cx);
            return true;
        }
        false
    }

    /// Enter or a picker choice puts the caret back into the
    /// block's text when the block itself was selected.
    pub(crate) fn back_to_text(&mut self, id: BlockId, cx: &mut Context<Self>) {
        if self.selection == Selection::Blocks(vec![id]) && self.snapshot().edits_text(id) {
            self.select(Selection::caret(id, 0), cx);
        }
    }

    /// The block a key would open the block menu of: the caret's, the
    /// first selected block, or the table a cell selection is in.
    pub(crate) fn block_for_menu(&self) -> Option<BlockId> {
        match &self.selection {
            Selection::Text { head, .. } => Some(head.block),
            Selection::Blocks(blocks) => blocks.first().copied(),
            Selection::Cells { table, .. } | Selection::CellText { table, .. } => Some(*table),
            _ => None,
        }
    }
}

impl EditorView {
    /// The block menu key: opens the menu of the block the caret is in,
    /// beside the block, with the keys on its first row.
    pub(crate) fn open_block_menu_by_keys(&mut self, cx: &mut Context<Self>) {
        let Some(block) = self.state.read(cx).block_for_menu() else { return };
        let Some(bounds) = self.row_bounds(block) else { return };
        self.edit(cx, |s, cx| {
            s.open_block_menu(block, bounds.origin, cx);
            s.step_block_menu(true, cx);
        });
    }

    /// The arrows in an open list of languages or icons. `false` when
    /// none is open.
    pub(crate) fn step_picker(&mut self, forward: bool, cx: &mut Context<Self>) -> bool {
        let open = {
            let state = self.state.read(cx);
            state.language_picker().is_some() || state.icon_picker().is_some()
        };
        if open {
            self.edit(cx, |s, cx| {
                s.step_picker(forward, cx);
            });
        }
        open
    }
}
