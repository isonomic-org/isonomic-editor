// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bringing the snapshot up to date after the replicated document
//! changed from outside a transaction: an undo, a redo or an import.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use editor_model::Changes;
use loro::event::{Diff, DiffEvent};
use loro::{Index, TreeDiffItem, TreeID, TreeParentId};

use super::Store;
use super::tally::Tally;
use crate::read;

/// What the replicated document reported as changed while the store
/// was listening.
#[derive(Default)]
struct Seen {
    /// A change that names neither a block nor a step of the tree.
    unknown: bool,
    /// Blocks created, moved and removed, in the order reported.
    tree: Vec<TreeDiffItem>,
    /// Blocks whose type, properties, tunes or text changed, each once,
    /// in the order reported.
    nodes: Vec<TreeID>,
    listed: HashSet<TreeID>,
}

#[derive(Default)]
pub(super) struct Watch {
    armed: AtomicBool,
    seen: Mutex<Seen>,
}

impl Watch {
    /// The subscriber that records changes while the watch is armed.
    pub fn listener(self: &Arc<Self>) -> Arc<dyn Fn(DiffEvent) + Send + Sync> {
        let sink = self.clone();
        Arc::new(move |event| {
            if !sink.armed.load(Ordering::Relaxed) {
                return;
            }
            let Ok(mut seen) = sink.seen.lock() else { return };
            for change in &event.events {
                let node = change.path.iter().find_map(|(_, index)| match index {
                    Index::Node(node) => Some(*node),
                    _ => None,
                });
                match (&change.diff, node) {
                    (Diff::Tree(tree), None) => seen.tree.extend(tree.diff.iter().cloned()),
                    (Diff::Tree(_), Some(_)) | (_, None) => seen.unknown = true,
                    (_, Some(node)) => {
                        if seen.listed.insert(node) {
                            seen.nodes.push(node);
                        }
                    }
                }
            }
        })
    }
}

impl Store {
    /// Runs `act`, which changes the replicated document from outside
    /// a transaction, and brings the snapshot up to date: only the
    /// blocks that were reported are read. `act` returns whether it
    /// changed anything.
    pub(super) fn observe(&mut self, act: impl FnOnce(&mut Self) -> bool) -> Changes {
        if let Ok(mut seen) = self.watch.seen.lock() {
            *seen = Seen::default();
        }
        self.watch.armed.store(true, Ordering::Relaxed);
        let acted = act(self);
        self.watch.armed.store(false, Ordering::Relaxed);
        let seen = self.watch.seen.lock().map(|mut seen| std::mem::take(&mut *seen)).ok();
        let Some(seen) = seen.filter(|seen| !seen.unknown) else { return self.rebuild() };
        if seen.tree.is_empty() && seen.nodes.is_empty() {
            // Nothing reported: either nothing happened, or the change
            // was not reported and only a full read is safe.
            return if acted { self.rebuild() } else { Changes::default() };
        }
        let before = self.snapshot.clone();
        match self.follow(&seen) {
            Some(changes) => changes,
            None => {
                // The report did not fit the snapshot, or led past the
                // limit on blocks or depth: read everything, and report
                // the difference from where the snapshot stood.
                self.snapshot = before;
                self.rebuild()
            }
        }
    }

    /// Makes the reported changes in the snapshot. `None` when they
    /// cannot be followed; the snapshot is then partly changed.
    fn follow(&mut self, seen: &Seen) -> Option<Changes> {
        let mut changes = Tally::default();
        let mut gone = HashSet::new();
        if !seen.tree.is_empty() {
            if !self.exact {
                return None;
            }
            self.restructure(&seen.tree, &mut changes, &mut gone)?;
        }
        for node in &seen.nodes {
            let Some(id) = self.by_node.get(node).copied() else {
                // A change to a block that is no longer in the tree.
                let absent = gone.contains(node) || self.tree.is_node_deleted(node).ok()?;
                if absent || self.shut.contains(node) || self.held_out(*node) {
                    continue;
                }
                return None;
            };
            let handles = self.handles.get(&id)?;
            if handles.text.len_utf8() > self.limits.held_text_bytes() {
                // Past the ceiling: a full read leaves the block out.
                return None;
            }
            let (kind, props, tunes, text) = read::block_of(id, handles, &self.registry)?;
            // The block holds what the replica holds, past a content
            // limit or not, so offsets in one are offsets in the other;
            // past the ceiling it is refused and a full read leaves it
            // out.
            if self.snapshot.refresh(id, kind, props, tunes, text).ok()? {
                changes.changed(id);
            }
        }
        Some(changes.into_changes())
    }

    /// Whether a node the snapshot does not have stays out because it,
    /// or a parent the snapshot does not have either, is past the
    /// ceiling. Changes to such a block need no full read, so
    /// another replica typing in it costs this one nothing.
    pub(super) fn held_out(&self, node: TreeID) -> bool {
        let mut at = node;
        for _ in 0..=self.limits.depth {
            if self
                .tree
                .get_meta(at)
                .is_ok_and(|meta| read::past_ceiling(&meta, &self.registry, &self.limits))
            {
                return true;
            }
            match self.tree.parent(at) {
                Some(TreeParentId::Node(up)) if !self.by_node.contains_key(&up) => at = up,
                _ => return false,
            }
        }
        false
    }

    /// After a local transaction that removed or moved blocks while
    /// some were left out for a limit: room may have opened for them,
    /// so the document is read again and what came in is reported with
    /// what the transaction changed. The snapshot is then what a fresh
    /// read of the same bytes gives.
    pub(super) fn make_room(&mut self, changes: Changes) -> Changes {
        if self.exact || (changes.removed.is_empty() && changes.moved.is_empty()) {
            return changes;
        }
        let mut tally = Tally::from(changes);
        tally.merge(self.rebuild());
        tally.into_changes()
    }

    /// Re-reads the replicated document and reports what differs from
    /// the previous snapshot.
    pub(super) fn rebuild(&mut self) -> Changes {
        let read::Materialized { doc: snapshot, handles, exact, shut } =
            read::materialize(&self.tree, &self.registry, &self.limits);
        let changes = read::diff(&self.snapshot, &snapshot);
        for id in &changes.added {
            self.ids.observe(*id);
        }
        self.snapshot = snapshot;
        self.by_node = handles.iter().map(|(id, block)| (block.node, *id)).collect();
        self.handles = handles;
        self.exact = exact;
        self.shut = shut;
        self.full_reads += 1;
        self.generation = super::next_generation();
        changes
    }
}
