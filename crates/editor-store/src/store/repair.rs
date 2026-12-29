// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The repairs a change made outside a transaction calls for: an
//! import, an undo or a redo.

use editor_model::Changes;

use super::tally::Tally;
use super::{SYSTEM_ORIGIN, Store};
use crate::read;

impl Store {
    /// Runs the normalization pass after a change made outside a
    /// transaction and returns `changes` with its repairs. Repairs are
    /// this replica's own writes, kept out of its undo history. Ones
    /// the model refuses are not made at all: the snapshot still
    /// matches the replica, the refusal is kept for the caller to see,
    /// and what called for them is looked at again by the next repairs.
    pub(super) fn repair(&mut self, mut changes: Changes) -> Changes {
        self.unrepaired = None;
        let pending = std::mem::take(&mut self.pending);
        let refused = |changes: &Changes| {
            let mut wanted = Tally::from(pending.clone());
            wanted.merge(changes.clone());
            wanted.into_changes()
        };
        let surplus = self.surplus_fillers();
        let mut staged = self.stage(&surplus, changes.clone(), &pending);
        if staged.is_err() && !pending.is_empty() {
            // The earlier repairs may never be accepted: they must not
            // hold back the ones this change calls for.
            let alone = self.stage(&surplus, changes.clone(), &Changes::default());
            if let (Ok(_), Err(error)) = (&alone, staged) {
                self.unrepaired = Some(error);
                self.pending = pending.clone();
            }
            staged = alone;
        }
        match staged {
            Ok(staged) if staged.is_empty() => {}
            Ok(staged) => {
                // Set only when there is a commit to make: an origin left
                // set would mark the next local change as no undo step.
                self.doc.set_next_commit_origin(SYSTEM_ORIGIN);
                self.mark_filler(&staged.filled);
                let written = self.write(staged);
                self.doc.commit();
                match written {
                    Ok(repaired) => changes = repaired,
                    Err(error) => {
                        self.unrepaired = Some(error);
                        self.pending = refused(&changes);
                        let before = self.snapshot.clone();
                        self.rebuild();
                        // What the change and the part of the repairs
                        // that was written changed, together.
                        let since = read::diff(&before, &self.snapshot);
                        let mut all = Tally::from(changes);
                        all.merge(since);
                        changes = all.into_changes();
                    }
                }
            }
            Err(error) => {
                self.unrepaired = Some(error);
                self.pending = refused(&changes);
            }
        }
        changes
    }
}
