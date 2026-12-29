// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

mod apply;
mod census;
mod entries;
#[cfg(test)]
mod entry_tests;
mod filler;
mod fork;
mod history;
mod joint;
mod lazy;
mod refresh;
mod repair;
mod spans;
mod structure;
mod tally;
#[cfg(test)]
mod tests;
mod whole;

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use editor_model::{
    BlockId, Changes, Document, Intent, Limits, Normalizer, Registry, Selection, SeqIds,
    Transaction,
};
use loro::{
    ExpandType, ExportMode, LoroDoc, LoroTree, StyleConfig, StyleConfigMap, Subscription, TreeID,
    UndoManager, VersionVector,
};

pub use self::history::{Checkpoint, diff};
pub use self::joint::JointHistory;
use self::refresh::Watch;
use crate::convert::{ATOM_KEY, MOST_VALUE_LEVELS};
use crate::error::{StoreError, replication};
use crate::feed::{Feed, Origin};
use crate::read::{self, Handles};

const TREE: &str = "blocks";
const SYSTEM_ORIGIN: &str = "sys:normalize";
const MAX_UNDO_COMMITS: usize = 100_000;
const NORMALIZE_PASSES: usize = 4;

/// The outcome of an undo or a redo.
#[derive(Clone, Debug, PartialEq)]
pub struct Undone {
    pub changes: Changes,
    /// The selection to restore.
    pub selection: Option<Selection>,
}

struct Step {
    commits: usize,
    intent: Intent,
    before: Option<Selection>,
    after: Option<Selection>,
    /// Its number in the joint history: when it was recorded or done
    /// again, or once undone, when that was.
    at: u64,
}

/// One replicated document and its current snapshot.
pub struct Store {
    watch: Arc<Watch>,
    _subscription: Subscription,
    by_node: HashMap<TreeID, BlockId>,
    /// The snapshot holds every node of the replicated tree, so a
    /// place in one is the same place in the other.
    exact: bool,
    /// Nodes the last full read left out whatever they hold; see
    /// [`read::Materialized::shut`].
    shut: HashSet<TreeID>,
    full_reads: usize,
    generation: u64,
    pub(crate) doc: LoroDoc,
    tree: LoroTree,
    undo: UndoManager,
    registry: Arc<Registry>,
    limits: Limits,
    pub(crate) snapshot: Document,
    pub(crate) handles: HashMap<BlockId, Handles>,
    ids: SeqIds,
    /// Undo steps, oldest first.
    steps: VecDeque<Step>,
    /// The commits of every undo step in `steps`, kept as they change.
    step_commits: usize,
    /// The most commits the undo history holds.
    max_commits: usize,
    undone: Vec<Step>,
    joint: JointHistory,
    /// The next change joins the last undo step.
    join_next: bool,
    normalizer: Option<Normalizer>,
    /// Why the last import's repairs were not made.
    unrepaired: Option<StoreError>,
    /// What the imports whose repairs were not made changed. The next
    /// import's normalizing pass looks at these blocks too.
    pending: Changes,
    /// The table cells the change being made wrote or read again, for
    /// its spans; every cell of a changed table after a full read.
    touched: Vec<(BlockId, editor_model::CellKey)>,
    all_cells: bool,
    /// The tables' filled cells, and those held back past a cell limit.
    census: crate::tables::census::Census,
    feeds: crate::feed::Feeds,
}

impl Store {
    /// An empty document. `replica` must be unique among the replicas
    /// that will ever edit this document.
    pub fn new(registry: Arc<Registry>, replica: u64) -> Self {
        Self::with_limits(registry, replica, Limits::default())
    }

    pub fn with_limits(registry: Arc<Registry>, replica: u64, limits: Limits) -> Self {
        Self::assemble(Self::blank(replica), registry, limits)
    }

    /// An empty replicated document with its text styles declared.
    fn blank(replica: u64) -> LoroDoc {
        let doc = LoroDoc::new();
        // A replica number the library rejects falls back to its own.
        let _ = doc.set_peer_id(replica);
        let mut styles = StyleConfigMap::new();
        for kind in editor_model::MarkKind::ALL {
            let expand = if kind.expands() { ExpandType::After } else { ExpandType::None };
            styles.insert(kind.key().into(), StyleConfig { expand });
        }
        styles.insert(ATOM_KEY.into(), StyleConfig { expand: ExpandType::None });
        doc.config_text_style(styles);
        // Set before anything is imported: set on a tree already read,
        // it decodes the whole tree once more.
        doc.get_tree(TREE).enable_fractional_index(0);
        doc
    }

    fn assemble(doc: LoroDoc, registry: Arc<Registry>, limits: Limits) -> Self {
        // Values are read from the replica at most `MOST_VALUE_LEVELS`
        // deep; holding the nesting limit below that makes a value cut
        // there one past the limit, so it is left out and flagged.
        let value_depth = limits.value_depth.min(MOST_VALUE_LEVELS - 1);
        let limits = Limits { value_depth, ..limits };
        let tree = doc.get_tree(TREE);
        let mut undo = UndoManager::new(&doc);
        undo.set_merge_interval(0);
        undo.set_max_undo_steps(MAX_UNDO_COMMITS);
        undo.add_exclude_origin_prefix("sys:");
        let snapshot = Document::with_limits(registry.clone(), limits.clone());
        let watch = Arc::new(Watch::default());
        let subscription = doc.subscribe_root(watch.listener());
        Self {
            watch,
            _subscription: subscription,
            by_node: HashMap::new(),
            exact: true,
            shut: HashSet::new(),
            full_reads: 0,
            generation: next_generation(),
            ids: SeqIds::new(doc.peer_id()),
            doc,
            tree,
            undo,
            registry,
            limits,
            snapshot,
            handles: HashMap::new(),
            steps: VecDeque::new(),
            step_commits: 0,
            max_commits: MAX_UNDO_COMMITS,
            undone: Vec::new(),
            joint: JointHistory::default(),
            join_next: false,
            normalizer: None,
            unrepaired: None,
            pending: Changes::default(),
            touched: Vec::new(),
            all_cells: false,
            census: Default::default(),
            feeds: Default::default(),
        }
    }

    /// Opens a document from bytes written by [`Store::export_snapshot`]
    /// or [`Store::export_since`], under the default limits. Table cells
    /// are not read yet (B36): rows show no cells until they are read,
    /// so a caller that writes the snapshot out, or reads whole tables
    /// from it, calls [`Store::read_all`] first.
    pub fn open(registry: Arc<Registry>, replica: u64, bytes: &[u8]) -> Result<Self, StoreError> {
        Self::open_with_limits(registry, replica, bytes, Limits::default())
    }

    /// Opens a document as [`Store::open`] does, under `limits`: blocks
    /// past them are left out of the snapshot, and edits are held to them.
    pub fn open_with_limits(
        registry: Arc<Registry>,
        replica: u64,
        bytes: &[u8],
        limits: Limits,
    ) -> Result<Self, StoreError> {
        // Bytes are read before anything listens to the document, so
        // opening does not compute a change event for every block.
        let doc = Self::blank(replica);
        doc.import(bytes).map_err(replication)?;
        let mut store = Self::assemble(doc, registry, limits);
        // Table cells are read later (B36).
        store.read_tree(true);
        store.observe_every_id();
        Ok(store)
    }

    /// A feed of every change summary from now on (B20), holding at
    /// most `capacity` items before it is told to read again.
    pub fn subscribe(&mut self, capacity: usize) -> Feed {
        self.feeds.subscribe(capacity)
    }

    pub fn set_normalizer(&mut self, normalizer: Normalizer) {
        self.normalizer = Some(normalizer);
    }

    /// The current snapshot. Cheap to clone and safe to keep.
    pub fn snapshot(&self) -> Document {
        self.snapshot.clone()
    }

    /// How many times the whole replicated document has been read to
    /// make the snapshot. Edits, and undo, redo and imports that can be
    /// followed block by block, do not add to it.
    pub fn full_reads(&self) -> usize {
        self.full_reads
    }

    /// Names the snapshot's lineage, unique in this process: it is new
    /// for each store and after each full read, when block revisions
    /// start again. Caches keyed on revisions are kept while it holds.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn replica(&self) -> u64 {
        self.doc.peer_id()
    }

    /// The source of new block IDs for this replica.
    pub fn ids(&mut self) -> &mut SeqIds {
        &mut self.ids
    }

    /// Makes the next change part of the last undo step, whatever the
    /// selection did in between and whatever kind of change it is. For
    /// a run of edits that is one act to the person making it, such as
    /// an input method replacing the text it is composing. It applies
    /// to the next call to [`Store::apply`] only; pass `false` to take
    /// the request back if that call turns out not to be needed.
    pub fn join_next(&mut self, join: bool) {
        self.join_next = join;
    }

    /// Applies a transaction atomically: all of it, plus the repairs
    /// it calls for, or nothing. `before` is the selection the user
    /// had, restored by undo. One that changes nothing is no step.
    pub fn apply(
        &mut self,
        tx: &Transaction,
        before: Option<&Selection>,
    ) -> Result<Changes, StoreError> {
        self.apply_recorded(tx, before, true)
    }

    /// Applies a transaction as [`Store::apply`] does, but as no undo
    /// step, whatever was recorded before it: undo passes over it to
    /// the step before. For what a new or loaded document starts
    /// with, which undo must not take away. The redo history is
    /// cleared.
    pub fn apply_unrecorded(&mut self, tx: &Transaction) -> Result<Changes, StoreError> {
        self.apply_recorded(tx, None, false)
    }

    fn apply_recorded(
        &mut self,
        tx: &Transaction,
        before: Option<&Selection>,
        record: bool,
    ) -> Result<Changes, StoreError> {
        let old = self.snapshot.clone();
        let read = self.read_for(tx);
        let changes = lazy::changed_too(self.apply_steps(tx, before, record)?, read);
        let changes = self.with_text(&old, changes);
        let origin = if record { Origin::Local(tx.intent) } else { Origin::Unrecorded };
        self.feeds.publish(origin, vec![self.replica()], &changes);
        Ok(changes)
    }

    fn apply_steps(
        &mut self,
        tx: &Transaction,
        before: Option<&Selection>,
        record: bool,
    ) -> Result<Changes, StoreError> {
        let join = std::mem::take(&mut self.join_next);
        // The model refuses a transaction before anything is written,
        // so one that fails leaves nothing in the history that other
        // replicas receive.
        let staged = self.stage(&tx.ops, Changes::default(), &Changes::default())?;
        if staged.is_empty() {
            return Ok(staged.into_changes());
        }
        // Before the version a refused write rolls back to, so a refusal
        // never takes an entry back, nor the step before it.
        self.make_entries(&staged)?;
        let version = self.doc.oplog_vv();
        let filled = staged.filled.clone();
        let changes = match self.write(staged) {
            Ok(changes) => changes,
            Err(error) => {
                // The replication library refused a write part of the
                // way through: take back what it did accept, and only
                // that, so the last step stays when nothing was written.
                self.doc.commit();
                // An accepted operation can write nothing (a property
                // set to the value it has); then the commit is empty,
                // and undoing would take back the step before it.
                if self.doc.oplog_vv() != version {
                    let _ = self.undo.undo();
                    self.undone.clear();
                }
                self.rebuild();
                return Err(error);
            }
        };
        if !record {
            // An excluded origin keeps the commit out of the undo
            // manager, so undo skips it at any point in the history.
            self.doc.set_next_commit_origin(SYSTEM_ORIGIN);
        }
        self.mark_filler(&filled);
        self.doc.commit();
        if self.doc.oplog_vv() == version {
            // Nothing reached the replicated document, so there is no
            // commit for an undo step to take back. An empty commit
            // drops the origin set above.
            return Ok(changes);
        }
        let changes = self.make_room(changes);
        self.undone.clear();
        self.joint.cut();
        if !record {
            return Ok(changes);
        }
        let after = tx.selection.clone();
        self.step_commits += 1;
        match self.steps.back_mut() {
            Some(last)
                if join
                    || (tx.intent == Intent::Typing
                        && last.intent == Intent::Typing
                        && self.joint.is_last(last.at)
                        && last.after.is_some()
                        && last.after.as_ref() == before) =>
            {
                last.commits += 1;
                last.after = after;
                last.at = self.joint.step();
            }
            _ => self.steps.push_back(Step {
                commits: 1,
                intent: tx.intent,
                before: before.cloned(),
                after,
                at: self.joint.step(),
            }),
        }
        // The oldest steps go once the history holds more commits
        // than the replication library keeps.
        while self.step_commits > self.max_commits {
            let Some(oldest) = self.steps.pop_front() else { break };
            self.step_commits -= oldest.commits;
        }
        Ok(changes)
    }

    pub fn can_undo(&self) -> bool {
        !self.steps.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        self.undone.last().is_some_and(|step| !self.joint.is_past(step.at))
    }

    /// Reverts this replica's last step. Other replicas' edits stay.
    pub fn undo(&mut self) -> Option<Undone> {
        let step = self.steps.pop_back()?;
        self.step_commits -= step.commits;
        let old = self.snapshot.clone();
        let changes = self.observe(|store| {
            (0..step.commits).fold(false, |any, _| store.undo.undo().unwrap_or(false) || any)
        });
        let changes = self.repair(changes);
        let changes = self.with_text(&old, changes);
        self.feeds.publish(Origin::Undo, vec![self.replica()], &changes);
        let selection = step.before.clone();
        self.undone.push(Step { at: self.joint.tick(), ..step });
        Some(Undone { changes, selection })
    }

    pub fn redo(&mut self) -> Option<Undone> {
        if !self.can_redo() {
            // Something was done since, here or in a store that shares
            // the history.
            self.undone.clear();
        }
        let step = self.undone.pop()?;
        let old = self.snapshot.clone();
        let changes = self.observe(|store| {
            (0..step.commits).fold(false, |any, _| store.undo.redo().unwrap_or(false) || any)
        });
        let changes = self.repair(changes);
        let changes = self.with_text(&old, changes);
        self.feeds.publish(Origin::Redo, vec![self.replica()], &changes);
        let selection = step.after.clone();
        self.step_commits += step.commits;
        self.steps.push_back(Step { at: self.joint.step(), ..step });
        Some(Undone { changes, selection })
    }

    /// The whole document with its history.
    pub fn export_snapshot(&self) -> Result<Vec<u8>, StoreError> {
        self.doc.export(ExportMode::Snapshot).map_err(replication)
    }

    /// An opaque version marker to hand to another replica.
    pub fn version(&self) -> Vec<u8> {
        self.doc.oplog_vv().encode()
    }

    /// Everything a replica at `version` is missing.
    pub fn export_since(&self, version: &[u8]) -> Result<Vec<u8>, StoreError> {
        let version = VersionVector::decode(version).map_err(replication)?;
        self.doc.export(ExportMode::updates(&version)).map_err(replication)
    }

    /// Merges bytes from another replica and reports what changed.
    pub fn import(&mut self, bytes: &[u8]) -> Result<Changes, StoreError> {
        let mut imported = Ok(());
        let replica = self.doc.peer_id();
        let known = self.doc.oplog_vv();
        let ours = known.get(&replica).copied();
        let old = self.snapshot.clone();
        let changes = self.observe(|store| {
            let before = store.doc.oplog_frontiers();
            imported = store.doc.import(bytes).map(|_| ()).map_err(replication);
            before != store.doc.oplog_frontiers()
        });
        if self.doc.oplog_vv().get(&replica).copied() != ours {
            // This replica's own earlier edits came back, perhaps with
            // blocks it deleted before: their IDs stay taken.
            self.observe_every_id();
        }
        imported?;
        let changes = self.repair(changes);
        let changes = self.with_text(&old, changes);
        let mut senders: Vec<u64> = (self.doc.oplog_vv().iter())
            .filter(|(peer, counter)| known.get(peer) != Some(counter))
            .map(|(peer, _)| *peer)
            .collect();
        senders.sort_unstable();
        self.feeds.publish(Origin::Remote, senders, &changes);
        Ok(changes)
    }

    /// Makes sure no new ID repeats one the tree ever held, a deleted
    /// block's included: IDs are never reused.
    fn observe_every_id(&mut self) {
        for id in read::every_id(&self.tree, &self.by_node) {
            self.ids.observe(id);
        }
    }

    /// Why the repairs the last import, undo or redo called for were
    /// not made, if they were not: the document is then as the replica
    /// holds it. The next import, undo or redo tries them again,
    /// whichever blocks it touches itself.
    pub fn repair_error(&self) -> Option<&StoreError> {
        self.unrepaired.as_ref()
    }
}

/// A generation no store in this process has had.
fn next_generation() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}
