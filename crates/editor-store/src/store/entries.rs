// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The entries a table edit needs (B33): the table's objects when its
//! block has none, and a cell's text on its first edit. They are made
//! after the model and these checks accept the edit and before the
//! edit is written, in a commit of their own that undo passes over:
//! undoing the edit takes back the text and keeps the entry, and with
//! it what another replica typed there meanwhile.

use editor_model::{BlockId, ModelError};

use super::Store;
use super::apply::Staged;
use crate::error::{StoreError, replication};
use crate::tables::write::{Entry, make, needs};

/// Kept out of the undo history, as repairs are.
const ENTRIES_ORIGIN: &str = "sys:entries";

const CELL_OBJECTS: &str = "table cell objects";

impl Store {
    /// Makes the entries the staged edits need. An edit refused here,
    /// for a key that holds something else, makes no entry at all.
    pub(super) fn make_entries(&mut self, staged: &Staged) -> Result<(), StoreError> {
        let mut wanted: Vec<(BlockId, Vec<Entry>)> = Vec::new();
        for op in staged.ops().filter(|op| op.is_table_edit()) {
            // A table inserted in the same transaction brings its own.
            let Some(handles) = self.handles.get(&op.target()) else { continue };
            let at = match wanted.iter().position(|(id, _)| *id == op.target()) {
                Some(at) => at,
                None => {
                    wanted.push((op.target(), Vec::new()));
                    wanted.len() - 1
                }
            };
            needs(&handles.meta, op, &mut wanted[at].1).map_err(replication)?;
        }
        if wanted.iter().all(|(_, entries)| entries.is_empty()) {
            return Ok(());
        }
        // A cell's first edit makes a cell object, and cell objects are
        // never taken out: past the limit, no new one is made (B35).
        // The model does not see cells of removed rows and columns, so
        // the store counts them here.
        for (id, entries) in &wanted {
            let new = entries.iter().filter(|entry| matches!(entry, Entry::Cell(_))).count();
            let Some(handles) = self.handles.get(id) else { continue };
            let held = crate::tables::read::objects(&handles.meta);
            if new > 0 && held.saturating_add(new) > self.limits.table_cell_objects {
                return Err(ModelError::Limit(CELL_OBJECTS).into());
            }
        }
        let mut made = Ok(());
        'all: for (id, entries) in &wanted {
            let Some(handles) = self.handles.get(id) else { continue };
            for entry in entries {
                made = make(&handles.meta, entry).map_err(replication);
                if made.is_err() {
                    break 'all;
                }
            }
        }
        // Whatever was made stays an entry: it is the same object every
        // replica makes, and holds nothing yet.
        self.doc.set_next_commit_origin(ENTRIES_ORIGIN);
        self.doc.commit();
        made
    }
}
