// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An app's commands in an editor: run by name, on the editor's
//! selection and, from a block's menu or handle, on that block.

use std::panic::{AssertUnwindSafe, catch_unwind};

use editor_commands::{CommandCx, Commands, Edit};
use editor_model::{BlockId, Intent, PropValue};
use ui::Context;

use crate::state::EditorState;

impl EditorState {
    /// Gives the editor an app's commands, replacing those it had.
    pub fn set_commands(&mut self, commands: Commands) {
        self.commands = commands;
    }

    pub fn commands(&self) -> &Commands {
        &self.commands
    }

    /// Runs command `name` with `args`, on `target` when it was run
    /// from that block's menu or handle. One undo step. `false`, with
    /// nothing changed, when the editor is read-only, no command has
    /// the name, the target is gone, the arguments are past the limits,
    /// the command makes no edit or panics, or the store refuses it.
    pub fn run_command(
        &mut self,
        name: &str,
        args: &PropValue,
        target: Option<BlockId>,
        cx: &mut Context<Self>,
    ) -> bool {
        let doc = self.snapshot();
        if self.is_read_only() || target.is_some_and(|id| !doc.contains(id)) {
            return false;
        }
        let selection = self.selection.clone();
        let commands = self.commands.clone();
        let mut command_cx = CommandCx::new(&doc, &selection, target, self.store.ids());
        let tx = commands.run(name, &mut command_cx, args);
        self.run(tx, cx)
    }

    /// Keeps the rows the open block menu's view gave, at most
    /// [`crate::extend::MOST_MENU_ITEMS`], each enabled only when its
    /// command is registered and says it can run on the block.
    pub(crate) fn set_block_menu_items(&mut self, mut items: Vec<crate::extend::MenuItem>) {
        let Some(block) = self.block_menu.as_ref().map(|menu| menu.block) else { return };
        items.truncate(crate::extend::MOST_MENU_ITEMS);
        let (doc, selection, commands) =
            (self.snapshot(), self.selection.clone(), self.commands.clone());
        let command_cx = CommandCx::new(&doc, &selection, Some(block), self.store.ids());
        for item in &mut items {
            item.enabled = item.enabled && commands.is_enabled(&item.command, &command_cx);
        }
        if let Some(menu) = self.block_menu.as_mut() {
            menu.items = Some(items);
        }
    }

    /// Applies what `make` returns, given the snapshot, the selection,
    /// `target` and a source of new IDs, as one transaction and one undo
    /// step. `false` when the editor is read-only, `make` returns `None`
    /// or an empty edit or panics, or the store refuses it.
    pub fn apply_edit(
        &mut self,
        target: Option<BlockId>,
        make: impl FnOnce(&mut CommandCx<'_>) -> Option<Edit>,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.is_read_only() {
            return false;
        }
        let (doc, selection) = (self.snapshot(), self.selection.clone());
        let mut command_cx = CommandCx::new(&doc, &selection, target, self.store.ids());
        // App code: a panic makes no edit.
        let made = catch_unwind(AssertUnwindSafe(|| make(&mut command_cx))).ok().flatten();
        let tx = made.filter(|edit| !edit.is_empty());
        self.run(tx.map(|edit| edit.into_transaction(Intent::Command)), cx)
    }
}
