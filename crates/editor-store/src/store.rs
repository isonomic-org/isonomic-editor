// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use editor_model::{
    ATOM_CHAR, BlockId, Changes, Content, Document, InlineText, Intent, Limits, Normalizer, Op,
    Position, Registry, Selection, SeqIds, Transaction,
};
use loro::cursor::Side;
use loro::event::Diff;
use loro::{
    ExpandType, ExportMode, Index, LoroDoc, LoroTree, StyleConfig, StyleConfigMap, Subscription,
    TreeID, UndoManager, VersionVector,
};

use crate::anchor::Anchor;
use crate::convert::ATOM_KEY;
use crate::error::{StoreError, replication};
use crate::read::{self, Handles};
use crate::write;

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
}

/// What the replicated document reported as changed while the store
/// was listening: the blocks, or that the tree's shape changed.
#[derive(Default)]
struct Seen {
    structure: bool,
    nodes: HashSet<TreeID>,
}

#[derive(Default)]
struct Watch {
    armed: AtomicBool,
    seen: Mutex<Seen>,
}

/// One replicated document and its current snapshot.
pub struct Store {
    watch: Arc<Watch>,
    _subscription: Subscription,
    by_node: HashMap<TreeID, BlockId>,
    full_reads: usize,
    generation: u64,
    doc: LoroDoc,
    tree: LoroTree,
    undo: UndoManager,
    registry: Arc<Registry>,
    limits: Limits,
    snapshot: Document,
    handles: HashMap<BlockId, Handles>,
    ids: SeqIds,
    steps: Vec<Step>,
    undone: Vec<Step>,
    /// The next change joins the last undo step.
    join_next: bool,
    normalizer: Option<Normalizer>,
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
        doc
    }

    fn assemble(doc: LoroDoc, registry: Arc<Registry>, limits: Limits) -> Self {
        let tree = doc.get_tree(TREE);
        tree.enable_fractional_index(0);
        let mut undo = UndoManager::new(&doc);
        undo.set_merge_interval(0);
        undo.set_max_undo_steps(MAX_UNDO_COMMITS);
        undo.add_exclude_origin_prefix("sys:");
        let snapshot = Document::with_limits(registry.clone(), limits.clone());
        let watch = Arc::new(Watch::default());
        let sink = watch.clone();
        let subscription = doc.subscribe_root(Arc::new(move |event| {
            if !sink.armed.load(Ordering::Relaxed) {
                return;
            }
            let Ok(mut seen) = sink.seen.lock() else { return };
            for change in &event.events {
                let node = change.path.iter().find_map(|(_, index)| match index {
                    Index::Node(node) => Some(*node),
                    _ => None,
                });
                match node {
                    Some(node) if !matches!(change.diff, Diff::Tree(_)) => {
                        seen.nodes.insert(node);
                    }
                    _ => seen.structure = true,
                }
            }
        }));
        Self {
            watch,
            _subscription: subscription,
            by_node: HashMap::new(),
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
            steps: Vec::new(),
            undone: Vec::new(),
            join_next: false,
            normalizer: None,
        }
    }

    /// Opens a document from bytes written by [`Store::export_snapshot`]
    /// or [`Store::export_since`].
    pub fn open(registry: Arc<Registry>, replica: u64, bytes: &[u8]) -> Result<Self, StoreError> {
        // Bytes are read before anything listens to the document, so
        // opening does not compute a change event for every block.
        let doc = Self::blank(replica);
        doc.import(bytes).map_err(replication)?;
        let mut store = Self::assemble(doc, registry, Limits::default());
        store.rebuild();
        store.observe_every_id();
        Ok(store)
    }

    pub fn set_normalizer(&mut self, normalizer: Normalizer) {
        self.normalizer = Some(normalizer);
    }

    /// The current snapshot. Cheap to clone and safe to keep.
    pub fn snapshot(&self) -> Document {
        self.snapshot.clone()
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
        let join = std::mem::take(&mut self.join_next);
        let mut changes = Changes::default();
        let mut dirty = false;
        let start = self.doc.oplog_frontiers();
        let mut result = self.apply_ops(&tx.ops, &mut changes, &mut dirty);
        if result.is_ok() {
            result = self.normalize(&mut changes, &mut dirty);
        }
        if let Err(error) = result {
            if dirty {
                self.doc.commit();
                // An accepted operation can write nothing (a property
                // set to the value it has); then the commit is empty,
                // and undoing would take back the step before it.
                if self.doc.oplog_frontiers() != start {
                    let _ = self.undo.undo();
                    self.undone.clear();
                }
                self.rebuild();
            }
            return Err(error);
        }
        if !dirty {
            return Ok(changes);
        }
        if !record {
            // An excluded origin keeps the commit out of the undo
            // manager, so undo skips it at any point in the history.
            self.doc.set_next_commit_origin(SYSTEM_ORIGIN);
        }
        self.doc.commit();
        if self.doc.oplog_frontiers() == start {
            // Nothing reached the replicated document, so there is no
            // commit for an undo step to take back. An empty commit
            // drops the origin set above.
            return Ok(changes);
        }
        self.undone.clear();
        if !record {
            return Ok(changes);
        }
        let after = tx.selection.clone();
        match self.steps.last_mut() {
            Some(last)
                if join
                    || (tx.intent == Intent::Typing
                        && last.intent == Intent::Typing
                        && last.after.is_some()
                        && last.after.as_ref() == before) =>
            {
                last.commits += 1;
                last.after = after;
            }
            _ => self.steps.push(Step {
                commits: 1,
                intent: tx.intent,
                before: before.cloned(),
                after,
            }),
        }
        let total: usize = self.steps.iter().map(|step| step.commits).sum();
        if total > MAX_UNDO_COMMITS {
            self.steps.remove(0);
        }
        Ok(changes)
    }

    pub fn can_undo(&self) -> bool {
        !self.steps.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    /// Reverts this replica's last step. Other replicas' edits stay.
    pub fn undo(&mut self) -> Option<Undone> {
        let step = self.steps.pop()?;
        let changes = self.observe(|store| {
            (0..step.commits).fold(false, |any, _| store.undo.undo().unwrap_or(false) || any)
        });
        let changes = self.repair(changes);
        let selection = step.before.clone();
        self.undone.push(step);
        Some(Undone { changes, selection })
    }

    pub fn redo(&mut self) -> Option<Undone> {
        let step = self.undone.pop()?;
        let changes = self.observe(|store| {
            (0..step.commits).fold(false, |any, _| store.undo.redo().unwrap_or(false) || any)
        });
        let changes = self.repair(changes);
        let selection = step.after.clone();
        self.steps.push(step);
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
        let ours = self.doc.oplog_vv().get(&replica).copied();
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
        Ok(self.repair(changes))
    }

    /// Runs the normalization pass after a change made outside a
    /// transaction (undo, redo, import), as a commit that is no undo
    /// step, and adds its repairs to `changes`.
    fn repair(&mut self, mut changes: Changes) -> Changes {
        let mut dirty = false;
        let repaired = self.normalize(&mut changes, &mut dirty);
        if dirty {
            // Set only when there is a commit to make: an origin left
            // set would mark the next local change as no undo step.
            self.doc.set_next_commit_origin(SYSTEM_ORIGIN);
            self.doc.commit();
        }
        if repaired.is_err() {
            self.rebuild();
        }
        changes
    }

    /// An anchor at a position, or `None` when the block is gone or
    /// has no text.
    pub fn anchor(&self, at: Position) -> Option<Anchor> {
        let block = self.snapshot.get(at.block)?;
        let text = block.content.text();
        let chars = text.get(..at.offset)?.chars().count();
        let cursor = self.handles.get(&at.block)?.text.get_cursor(chars, Side::Middle);
        Some(Anchor { block: at.block, cursor, affinity: at.affinity })
    }

    /// Where an anchor points now.
    pub fn resolve(&self, anchor: &Anchor) -> Option<Position> {
        let block = self.snapshot.get(anchor.block)?;
        let text = block.content.text();
        let chars = match &anchor.cursor {
            Some(cursor) => self.doc.get_cursor_pos(cursor).ok()?.current.pos,
            None => 0,
        };
        let offset = text.char_indices().nth(chars).map_or(text.len(), |(byte, _)| byte);
        Some(Position { block: anchor.block, offset, affinity: anchor.affinity })
    }

    fn apply_ops(
        &mut self,
        ops: &[Op],
        changes: &mut Changes,
        dirty: &mut bool,
    ) -> Result<(), StoreError> {
        for op in ops {
            let doomed = match op {
                Op::RemoveBlock { id } if self.snapshot.contains(*id) => self.snapshot.subtree(*id),
                _ => Vec::new(),
            };
            let doomed_nodes: Vec<TreeID> = doomed
                .iter()
                .filter_map(|id| self.handles.get(id))
                .map(|block| block.node)
                .collect();
            self.snapshot.apply(op)?;
            let id = op.target();
            let content = self.snapshot.get(id).map(|block| block.content.clone());
            let kept = content.as_ref().map(Content::to_inline);
            let plain;
            let written = match (op, &content) {
                (Op::ReplaceText { range, with, .. }, Some(Content::Plain(_))) => {
                    let text: String = with.text().chars().filter(|ch| *ch != ATOM_CHAR).collect();
                    plain = Op::ReplaceText {
                        id,
                        range: range.clone(),
                        with: InlineText::plain(&text),
                    };
                    &plain
                }
                _ => op,
            };
            *dirty = true;
            write::apply(&self.tree, &mut self.handles, written, kept).map_err(replication)?;
            for gone in doomed {
                self.handles.remove(&gone);
            }
            for node in doomed_nodes {
                self.by_node.remove(&node);
            }
            if let (Op::InsertBlock { .. }, Some(block)) = (op, self.handles.get(&id)) {
                self.by_node.insert(block.node, id);
            }
            if matches!(op, Op::ReplaceText { .. } | Op::AddMark { .. } | Op::RemoveMark { .. })
                && let (Some(handles), Some(content)) = (self.handles.get(&id), &content)
            {
                let stored = read::text_of(&handles.text);
                if content.has_text() && stored != content.to_inline() {
                    self.snapshot.set_text(id, stored)?;
                }
            }
            changes.record(op);
        }
        Ok(())
    }

    fn normalize(&mut self, changes: &mut Changes, dirty: &mut bool) -> Result<(), StoreError> {
        let Some(mut normalizer) = self.normalizer.take() else {
            return Ok(());
        };
        let mut result = Ok(());
        for _ in 0..NORMALIZE_PASSES {
            let ops = normalizer(&self.snapshot, changes, &mut self.ids);
            if ops.is_empty() {
                break;
            }
            result = self.apply_ops(&ops, changes, dirty);
            if result.is_err() {
                break;
            }
        }
        self.normalizer = Some(normalizer);
        result
    }

    /// How many times the whole document has been re-read. Undo, redo
    /// and import refresh only the blocks that changed unless the
    /// tree's shape changed; tests watch this to keep it so.
    #[doc(hidden)]
    pub fn full_reads(&self) -> usize {
        self.full_reads
    }

    /// Names the snapshot's lineage, unique in this process: it is new
    /// for each store and after each full read, when block revisions
    /// start again. Caches keyed on revisions are kept while it holds.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Runs `act`, which changes the replicated document from outside
    /// a transaction, and brings the snapshot up to date. `act`
    /// returns whether it changed anything.
    fn observe(&mut self, act: impl FnOnce(&mut Self) -> bool) -> Changes {
        if let Ok(mut seen) = self.watch.seen.lock() {
            *seen = Seen::default();
        }
        self.watch.armed.store(true, Ordering::Relaxed);
        let acted = act(self);
        self.watch.armed.store(false, Ordering::Relaxed);
        let seen = self.watch.seen.lock().map(|mut seen| std::mem::take(&mut *seen)).ok();
        let Some(seen) = seen.filter(|seen| !seen.structure) else { return self.rebuild() };
        if seen.nodes.is_empty() {
            // Nothing reported: either nothing happened, or the change
            // was not reported and only a full read is safe.
            return if acted { self.rebuild() } else { Changes::default() };
        }
        let mut changes = Changes::default();
        for node in seen.nodes {
            let read = self.by_node.get(&node).and_then(|id| {
                let block = read::block_of(self.handles.get(id)?, &self.registry)?;
                Some((*id, block))
            });
            let Some((id, (kind, props, tunes, text))) = read else { return self.rebuild() };
            match self.snapshot.refresh(id, kind, props, tunes, text) {
                Ok(true) => changes.changed.push(id),
                Ok(false) => {}
                Err(_) => return self.rebuild(),
            }
        }
        changes
    }

    /// Makes sure no new ID repeats one the tree ever held, a deleted
    /// block's included: IDs are never reused.
    fn observe_every_id(&mut self) {
        for id in read::every_id(&self.tree) {
            self.ids.observe(id);
        }
    }

    /// Re-reads the replicated document and reports what differs from
    /// the previous snapshot.
    fn rebuild(&mut self) -> Changes {
        let (snapshot, handles) = read::materialize(&self.tree, &self.registry, &self.limits);
        let changes = read::diff(&self.snapshot, &snapshot);
        for id in &changes.added {
            self.ids.observe(*id);
        }
        self.snapshot = snapshot;
        self.by_node = handles.iter().map(|(id, block)| (block.node, *id)).collect();
        self.handles = handles;
        self.full_reads += 1;
        self.generation = next_generation();
        changes
    }
}

/// A generation no store in this process has had.
fn next_generation() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}
