// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading the store, merging other replicas' updates and applying a
//! command's transaction from outside the view.

use editor_model::{Changes, Transaction};
use editor_store::{Store, StoreError};
use ui::Context;

use crate::state::{EditorEvent, EditorState};

impl EditorState {
    /// The store, to read: its version, and the updates another
    /// replica has not seen.
    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn can_redo(&self) -> bool {
        self.store.can_redo()
    }

    /// Merges updates exported by another replica of this document.
    /// Merging is allowed in a read-only editor: what is read-only is
    /// this editor, not the document. Sends [`EditorEvent::Merged`],
    /// also when the updates held nothing new; bytes that are not
    /// updates change nothing and give the store's error.
    pub fn merge(&mut self, updates: &[u8], cx: &mut Context<Self>) -> Result<Changes, StoreError> {
        let changes = self.store.import(updates)?;
        self.outside += 1;
        self.settle();
        self.edited_as(EditorEvent::Merged, cx);
        Ok(changes)
    }

    /// Applies a transaction built by a command, as one undo step, and
    /// moves the selection where it says. `false` when the editor is
    /// read-only or the store refused it; nothing changed then.
    pub fn apply(&mut self, tx: Transaction, cx: &mut Context<Self>) -> bool {
        self.run(Some(tx), cx)
    }
}
