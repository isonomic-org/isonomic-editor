// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bringing the snapshot up to date after the replicated document
//! changed from outside a transaction: an undo, a redo or an import.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use editor_model::{BlockId, CellKey, Changes, Table};
use loro::event::{Diff, DiffEvent};
use loro::{Index, TreeDiffItem, TreeID, TreeParentId};

use super::Store;
use super::tally::Tally;
use crate::read;
use crate::tables::{self, read::Named};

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
    /// What changed in the table objects of those blocks.
    tables: HashMap<TreeID, Named>,
}

/// Notes what an event inside a block's map names of a table: `path`
/// is what comes after the block's node.
fn name_table(named: &mut Named, path: &[Index], diff: &Diff) {
    match path {
        // The block's own map: its settings may have changed.
        [] => named.lists = true,
        [Index::Key(key), ..] if &**key == tables::ROWS || &**key == tables::COLUMNS => {
            named.lists = true;
        }
        [Index::Key(key)] if &**key == tables::CELLS => {
            if let Diff::Map(map) = diff {
                named.cells.extend(map.updated.keys().map(|key| key.to_string()));
            }
        }
        [Index::Key(key), Index::Key(cell), ..] if &**key == tables::CELLS => {
            named.cells.push(cell.to_string());
        }
        _ => {}
    }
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
                let at = change.path.iter().position(|(_, index)| matches!(index, Index::Node(_)));
                let node = at.and_then(|at| match &change.path[at].1 {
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
                        let rest: Vec<Index> = change.path[at.unwrap_or(0) + 1..]
                            .iter()
                            .map(|(_, i)| i.clone())
                            .collect();
                        name_table(seen.tables.entry(node).or_default(), &rest, &change.diff);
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
            let table = self.snapshot.get(id).and_then(|block| block.content.table()).is_some();
            if handles.text.len_utf8() > self.limits.held_text_bytes()
                || (table && tables::read::objects(&handles.meta) > self.limits.held_cell_objects())
            {
                // Past the ceiling: a full read leaves the block out.
                return None;
            }
            let (kind, props, tunes, text) = read::block_of(id, handles, &self.registry)?;
            if read::table_past_ceiling(&handles.meta, self.registry.content(&kind), &self.limits) {
                // A block whose type became a table past the ceiling.
                return None;
            }
            let was = self.snapshot.get(id).and_then(|block| block.content.table().cloned());
            // The block holds what the replica holds, past a content
            // limit or not, so offsets in one are offsets in the other;
            // past the ceiling it is refused and a full read leaves it
            // out.
            if self.snapshot.refresh(id, kind, props, tunes, text).ok()? {
                changes.changed(id);
            }
            let (changed, lists) = self.follow_table(id, was, seen.tables.get(node))?;
            if changed {
                changes.changed(id);
            }
            if lists {
                changes.rows(id);
            }
        }
        for id in self.settle_cells(changes.changes(), None) {
            changes.changed(id);
        }
        Some(changes.into_changes())
    }

    /// Reads again what a change named of a table block: all of it when
    /// it has just become a table. Whether anything differed, and
    /// whether its rows or columns did.
    fn follow_table(
        &mut self,
        id: BlockId,
        was: Option<Table>,
        named: Option<&Named>,
    ) -> Option<(bool, bool)> {
        let now = self.snapshot.get(id).and_then(|block| block.content.table().cloned());
        let Some(now) = now.filter(|_| self.handles.contains_key(&id)) else {
            return Some((false, false));
        };
        let read = match (was, named) {
            (Some(_), Some(named)) => self.read_named(id, &now, named),
            (Some(_), None) => return Some((false, false)),
            (None, _) => {
                // A block that has just become a table starts again.
                self.census.forget(id);
                tables::read::whole(&self.handles.get(&id)?.meta, &self.limits)
            }
        };
        let keys: Vec<CellKey> = read.cells.iter().map(|(key, _)| *key).collect();
        let lists_read = read.rows.is_some() || read.columns.is_some();
        // Row and column IDs from elsewhere are never drawn here again.
        for row in read.rows.iter().flatten() {
            self.ids.observe(BlockId(row.0));
        }
        for column in read.columns.iter().flatten() {
            self.ids.observe(BlockId(column.id.0));
        }
        for key in &keys {
            self.ids.observe(BlockId(key.row.0));
            self.ids.observe(BlockId(key.column.0));
        }
        if read.whole {
            self.all_cells = true;
        }
        let changed = self.take_table(id, read)?;
        let after = self.snapshot.get(id).and_then(|block| block.content.table());
        let lists = lists_read
            && after.is_some_and(|t| t.rows() != now.rows() || t.columns() != now.columns());
        self.touched.extend(keys.into_iter().map(|key| (id, key)));
        Some((changed, lists))
    }

    /// Makes sure no row or column ID the table's objects name is
    /// drawn here again.
    pub(super) fn observe_table(&mut self, id: BlockId) {
        let Some(handles) = self.handles.get(&id) else { return };
        for seen in tables::read::every_id(&handles.meta) {
            self.ids.observe(BlockId(seen));
        }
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
        let old = self.read_tree(false);
        let changes = read::diff(&old, &self.snapshot);
        for id in &changes.added {
            self.ids.observe(*id);
        }
        changes
    }

    /// Re-reads the replicated document as [`Store::rebuild`] does. The
    /// cells of tables are read again as far as they were read before;
    /// those of a table new to the store are read too, unless `lazy`, as
    /// when opening a document, leaves them to be read later (B36).
    /// Returns the previous snapshot. Only a rebuild needs its diff. Opening
    /// observes every ID separately, including those of deleted blocks.
    pub(super) fn read_tree(&mut self, lazy: bool) -> editor_model::Document {
        let loaded = read::materialize(&self.tree, &self.registry, &self.limits);
        let read::Materialized { doc, handles, exact, shut, tables, table_order } = loaded;
        let old = std::mem::replace(&mut self.snapshot, doc);
        self.by_node = handles.iter().map(|(id, block)| (block.node, *id)).collect();
        self.handles = handles;
        self.exact = exact;
        self.shut = shut;
        // The counts start again from what was read.
        self.census.tables = tables;
        self.census.total = 0;
        self.census.read.clear();
        self.read_after(&old, lazy, &table_order);
        self.settle_cells(&Changes::default(), Some(table_order));
        self.full_reads += 1;
        self.all_cells = true;
        self.generation = super::next_generation();
        old
    }
}
