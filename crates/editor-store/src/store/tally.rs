// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Collecting what changed, each block once per list, in time that
//! does not grow with how much has changed already.

use std::collections::HashSet;

use editor_model::{BlockId, Changes, Op};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum List {
    Added,
    Removed,
    Moved,
    Changed,
    Rows,
}

#[derive(Default)]
pub(super) struct Tally {
    changes: Changes,
    seen: HashSet<(List, BlockId)>,
}

impl Tally {
    /// Starts from what has changed already.
    pub fn from(changes: Changes) -> Self {
        let mut seen = HashSet::new();
        seen.extend(changes.added.iter().map(|id| (List::Added, *id)));
        seen.extend(changes.removed.iter().map(|id| (List::Removed, *id)));
        seen.extend(changes.moved.iter().map(|id| (List::Moved, *id)));
        seen.extend(changes.changed.iter().map(|id| (List::Changed, *id)));
        seen.extend(changes.rows.iter().map(|id| (List::Rows, *id)));
        Self { changes, seen }
    }

    /// Records one applied operation.
    pub fn record(&mut self, op: &Op) {
        let id = op.target();
        let (list, into) = match op {
            Op::InsertBlock { .. } => (List::Added, &mut self.changes.added),
            Op::RemoveBlock { .. } => (List::Removed, &mut self.changes.removed),
            Op::MoveBlock { .. } => (List::Moved, &mut self.changes.moved),
            _ => (List::Changed, &mut self.changes.changed),
        };
        // A block added in the same change is reported as added only.
        let fresh = list == List::Moved && self.seen.contains(&(List::Added, id));
        if !fresh && self.seen.insert((list, id)) {
            into.push(id);
        }
        if op.changes_lists() {
            self.rows(id);
        }
    }

    /// Records a table whose list of rows or of columns changed.
    pub fn rows(&mut self, id: BlockId) {
        if self.seen.insert((List::Rows, id)) {
            self.changes.rows.push(id);
        }
    }

    /// Records a block whose type, properties, tunes or text changed,
    /// unless it was added in the same change.
    pub fn changed(&mut self, id: BlockId) {
        if !self.seen.contains(&(List::Added, id)) && self.seen.insert((List::Changed, id)) {
            self.changes.changed.push(id);
        }
    }

    /// Adds what another round changed.
    pub fn merge(&mut self, more: Changes) {
        // Text spans are filled in once all rounds are merged.
        let Changes { added, removed, moved, changed, rows, .. } = more;
        let lists = [
            (List::Added, added, &mut self.changes.added),
            (List::Removed, removed, &mut self.changes.removed),
            (List::Moved, moved, &mut self.changes.moved),
            (List::Changed, changed, &mut self.changes.changed),
            (List::Rows, rows, &mut self.changes.rows),
        ];
        for (list, ids, into) in lists {
            for id in ids {
                if self.seen.insert((list, id)) {
                    into.push(id);
                }
            }
        }
    }

    pub fn changes(&self) -> &Changes {
        &self.changes
    }

    pub fn into_changes(self) -> Changes {
        self.changes
    }
}
