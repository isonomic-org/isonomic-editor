// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

mod apply;
mod refresh;
mod structure;
mod tally;

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use editor_model::{
    BlockId, Changes, Document, Intent, Limits, ModelError, Normalizer, Position, Registry,
    Selection, SeqIds, Transaction,
};
use loro::cursor::Side;
use loro::{
    ExpandType, ExportMode, LoroDoc, LoroTree, StyleConfig, StyleConfigMap, Subscription, TreeID,
    UndoManager, VersionVector,
};

use self::refresh::Watch;
use self::tally::Tally;
use crate::anchor::Anchor;
use crate::convert::ATOM_KEY;
use crate::read::{self, Handles};

const TREE: &str = "blocks";
const SYSTEM_ORIGIN: &str = "sys:normalize";
const MAX_UNDO_COMMITS: usize = 100_000;
const NORMALIZE_PASSES: usize = 4;

#[derive(Debug)]
pub enum StoreError {
    /// The model refused an operation; nothing was changed.
    Model(ModelError),
    /// The replication library refused an operation or an update.
    Replication(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Model(error) => write!(f, "{error}"),
            Self::Replication(error) => write!(f, "replication: {error}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<ModelError> for StoreError {
    fn from(error: ModelError) -> Self {
        Self::Model(error)
    }
}

fn replication(error: impl fmt::Display) -> StoreError {
    StoreError::Replication(error.to_string())
}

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

/// One replicated document and its current snapshot.
pub struct Store {
    watch: Arc<Watch>,
    _subscription: Subscription,
    by_node: HashMap<TreeID, BlockId>,
    /// The snapshot holds every node of the replicated tree, so a
    /// place in one is the same place in the other.
    exact: bool,
    full_reads: usize,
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
    /// Why the last import's repairs were not made.
    unrepaired: Option<StoreError>,
    /// What the imports whose repairs were not made changed. The next
    /// import's normalizing pass looks at these blocks too.
    pending: Changes,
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
        let subscription = doc.subscribe_root(watch.listener());
        Self {
            watch,
            _subscription: subscription,
            by_node: HashMap::new(),
            exact: true,
            full_reads: 0,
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
            unrepaired: None,
            pending: Changes::default(),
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
        Ok(store)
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
    /// had, restored by undo.
    pub fn apply(
        &mut self,
        tx: &Transaction,
        before: Option<&Selection>,
    ) -> Result<Changes, StoreError> {
        let join = std::mem::take(&mut self.join_next);
        // The model refuses a transaction before anything is written,
        // so one that fails leaves nothing in the history that other
        // replicas receive.
        let staged = self.stage(&tx.ops, Changes::default(), &Changes::default())?;
        if staged.is_empty() {
            return Ok(staged.into_changes());
        }
        let version = self.doc.oplog_vv();
        let changes = match self.write(staged) {
            Ok(changes) => changes,
            Err(error) => {
                // The replication library refused a write part of the
                // way through: take back what it did accept, and only
                // that, so the last step stays when nothing was written.
                self.doc.commit();
                if self.doc.oplog_vv() != version {
                    let _ = self.undo.undo();
                }
                self.undone.clear();
                self.rebuild();
                return Err(error);
            }
        };
        self.doc.commit();
        self.undone.clear();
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
        let selection = step.before.clone();
        self.undone.push(step);
        Some(Undone { changes, selection })
    }

    pub fn redo(&mut self) -> Option<Undone> {
        let step = self.undone.pop()?;
        let changes = self.observe(|store| {
            (0..step.commits).fold(false, |any, _| store.undo.redo().unwrap_or(false) || any)
        });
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
        let mut changes = self.observe(|store| {
            let before = store.doc.oplog_frontiers();
            imported = store.doc.import(bytes).map(|_| ()).map_err(replication);
            before != store.doc.oplog_frontiers()
        });
        imported?;
        // Repairs are this replica's own writes, kept out of its undo
        // history. Ones the model refuses are not made at all: the
        // snapshot still matches the replica, the refusal is kept for
        // the caller to see, and what called for them is looked at
        // again by the next import's repairs.
        self.unrepaired = None;
        let pending = std::mem::take(&mut self.pending);
        let refused = |changes: &Changes| {
            let mut wanted = Tally::from(pending.clone());
            wanted.merge(changes.clone());
            wanted.into_changes()
        };
        let mut staged = self.stage(&[], changes.clone(), &pending);
        if staged.is_err() && !pending.is_empty() {
            // The earlier repairs may never be accepted: they must not
            // hold back the ones this import calls for.
            let alone = self.stage(&[], changes.clone(), &Changes::default());
            if let (Ok(_), Err(error)) = (&alone, staged) {
                self.unrepaired = Some(error);
                self.pending = pending.clone();
            }
            staged = alone;
        }
        match staged {
            Ok(staged) if staged.is_empty() => {}
            Ok(staged) => {
                self.doc.set_next_commit_origin(SYSTEM_ORIGIN);
                let written = self.write(staged);
                self.doc.commit();
                match written {
                    Ok(repaired) => changes = repaired,
                    Err(error) => {
                        self.unrepaired = Some(error);
                        self.pending = refused(&changes);
                        let before = self.snapshot.clone();
                        self.rebuild();
                        // What the import and the part of the repairs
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
        Ok(changes)
    }

    /// Why the repairs the last import called for were not made, if
    /// they were not: the document is then as the other replica sent
    /// it. The next import tries them again, whichever blocks it
    /// touches itself.
    pub fn repair_error(&self) -> Option<&StoreError> {
        self.unrepaired.as_ref()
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
}
