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
    /// from that block's menu or handle. One undo step. A command whose
    /// edit only selects moves the selection, changes nothing and makes
    /// no undo step. `false`, with nothing changed, when the editor is
    /// read-only, no command has the name, the target is gone, the
    /// arguments are past the limits, the command makes no edit or
    /// panics, or the store refuses it.
    pub fn run_command(
        &mut self,
        name: &str,
        args: &PropValue,
        target: Option<BlockId>,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.is_read_only() || target.is_some_and(|id| !self.snapshot().contains(id)) {
            return false;
        }
        // A command builds its edit from the snapshot: the tables it may
        // copy or clear, its target's and the selection's, are read whole.
        self.read_tables_in(&target.into_iter().collect::<Vec<_>>());
        self.read_selected();
        let doc = self.snapshot();
        let selection = self.selection.clone();
        let commands = self.commands.clone();
        let mut command_cx = CommandCx::new(&doc, &selection, target, self.store.ids());
        let tx = commands.run(name, &mut command_cx, args);
        if let Some(tx) = tx.as_ref().filter(|tx| tx.ops.is_empty()) {
            let Some(selection) = tx.selection.clone() else { return false };
            self.select(selection, cx);
            return true;
        }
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

    /// As [`EditorState::apply_edit`] on `target`, but one undo step
    /// with the edits before it of the same `key` on the same block,
    /// when no other local change came between them; changes merged
    /// from other replicas do not break the run.
    pub fn apply_grouped(
        &mut self,
        target: BlockId,
        key: &str,
        make: impl FnOnce(&mut CommandCx<'_>) -> Option<Edit>,
        cx: &mut Context<Self>,
    ) -> bool {
        let joins = self.group.as_ref().is_some_and(|(block, last, at)| {
            *block == target && last == key && *at == self.local_changes
        });
        self.store.join_next(joins);
        let before = self.store.version();
        let done = self.apply_edit(Some(target), make, cx);
        // A call that applied nothing leaves no request behind.
        self.store.join_next(false);
        // Only an edit that wrote something starts or goes on with a
        // run: one that changed nothing made no step to join.
        if done && self.store.version() != before {
            self.group = Some((target, key.to_owned(), self.local_changes));
        }
        done
    }

    /// As [`EditorState::apply_edit`] on `target`, but as no undo step
    /// of its own: what the person did not do by hand, such as a result
    /// that arrived. Undo passes over it, and undoing the step that
    /// made the block takes the block away with what was settled into
    /// it. The selection stays, and a run of grouped edits goes on. It
    /// clears what redo would bring back, as any change does. It edits
    /// only `target` and what is under it: an edit that reaches any
    /// other block is refused whole.
    pub fn settle_edit(
        &mut self,
        target: BlockId,
        make: impl FnOnce(&mut CommandCx<'_>) -> Option<Edit>,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.is_read_only() {
            return false;
        }
        let (doc, selection) = (self.snapshot(), self.selection.clone());
        let mut command_cx = CommandCx::new(&doc, &selection, Some(target), self.store.ids());
        let made = catch_unwind(AssertUnwindSafe(|| make(&mut command_cx))).ok().flatten();
        let Some(edit) = made.filter(|edit| !edit.is_empty() && doc.contains(target)) else {
            return false;
        };
        let mut tx = edit.into_transaction(Intent::Command);
        tx.selection = None;
        // Inside: the block, what is under it, and what the edit inserts
        // there. It may not remove the block itself, which undo could
        // not bring back.
        let mut inserted = std::collections::HashSet::new();
        let mut reaches_out = false;
        for op in &tx.ops {
            let within =
                |id: BlockId| id == target || doc.is_ancestor(target, id) || inserted.contains(&id);
            reaches_out |= match op {
                editor_model::Op::InsertBlock { parent, block, .. } => {
                    let inside = parent.is_some_and(within);
                    if inside {
                        inserted.insert(block.id);
                    }
                    !inside
                }
                editor_model::Op::MoveBlock { id, parent, .. } => {
                    *id == target || !within(*id) || !parent.is_some_and(within)
                }
                editor_model::Op::RemoveBlock { id } => *id == target || !within(*id),
                op => !within(op.target()),
            };
        }
        if reaches_out {
            return false;
        }
        let Ok(changes) = self.store.apply_unrecorded(&tx) else { return false };
        self.reshaped(&changes);
        self.settle();
        self.edited_as(crate::state::EditorEvent::Edited, cx);
        true
    }
}
