// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Version checkpoints, read-only checkout, diff and compaction.

use editor_model::{Changes, Document};
use loro::{ExportMode, Frontiers, VersionVector};

use super::{Store, StoreError, TREE, replication};
use crate::read;

/// A version of the document, to check out, diff against or compact
/// at. Opaque; [`Checkpoint::to_bytes`] keeps it beside the document.
#[derive(Clone)]
pub struct Checkpoint {
    frontiers: Frontiers,
}

impl Checkpoint {
    pub fn to_bytes(&self) -> Vec<u8> {
        self.frontiers.encode()
    }

    /// A checkpoint from [`Checkpoint::to_bytes`]. Whether the
    /// document knows it is checked when it is used.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, StoreError> {
        Frontiers::decode(bytes).map(|frontiers| Self { frontiers }).map_err(replication)
    }
}

impl PartialEq for Checkpoint {
    fn eq(&self, other: &Self) -> bool {
        self.frontiers == other.frontiers
    }
}

impl Eq for Checkpoint {}

impl std::fmt::Debug for Checkpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Checkpoint").field("frontiers", &self.frontiers).finish()
    }
}

impl Store {
    /// The current version.
    pub fn checkpoint(&self) -> Checkpoint {
        Checkpoint { frontiers: self.doc.oplog_frontiers() }
    }

    /// The document as it was at `at`, read-only: the live document,
    /// its snapshot and its undo history are untouched. Fails when this
    /// replica has not seen `at`, or compaction dropped it.
    pub fn checkout(&self, at: &Checkpoint) -> Result<Document, StoreError> {
        self.known(at)?;
        if at.frontiers == self.doc.oplog_frontiers() {
            return Ok(self.snapshot.clone());
        }
        // The library cannot fork a compacted document at a version,
        // so that one is forked whole and moved back.
        let past = if self.doc.is_shallow() {
            let past = self.doc.fork();
            past.checkout(&at.frontiers).map_err(replication)?;
            past
        } else {
            self.doc.fork_at(&at.frontiers).map_err(replication)?
        };
        let (doc, _) = read::materialize(&past.get_tree(TREE), &self.registry, &self.limits);
        Ok(doc)
    }

    /// What changed between two checkpoints, in either order.
    pub fn diff(&self, from: &Checkpoint, to: &Checkpoint) -> Result<Changes, StoreError> {
        Ok(read::diff(&self.checkout(from)?, &self.checkout(to)?))
    }

    /// The whole document with history from `since` on only. A store
    /// opened from it cannot merge edits made before `since`, so cut
    /// only where every known replica has already been.
    pub fn export_compacted(&self, since: &Checkpoint) -> Result<Vec<u8>, StoreError> {
        self.known(since)?;
        if since.frontiers.is_empty() {
            return self.export_snapshot();
        }
        self.doc.export(ExportMode::shallow_snapshot(&since.frontiers)).map_err(replication)
    }

    /// Drops all history before the current version. The document is
    /// unchanged; undo and redo are cleared, and checkpoints before now
    /// can no longer be checked out.
    pub fn compact(&mut self) -> Result<(), StoreError> {
        let bytes = self.export_compacted(&self.checkpoint())?;
        let doc = Self::blank(self.replica());
        doc.import(&bytes).map_err(replication)?;
        let mut fresh = Self::assemble(doc, self.registry.clone(), self.limits.clone());
        fresh.normalizer = self.normalizer.take();
        std::mem::swap(&mut fresh.ids, &mut self.ids);
        fresh.full_reads = self.full_reads;
        fresh.rebuild();
        *self = fresh;
        Ok(())
    }

    /// Fails unless this replica holds the history up to `at`.
    fn known(&self, at: &Checkpoint) -> Result<(), StoreError> {
        let unknown = || StoreError::Replication("unknown version".into());
        let have = self.doc.oplog_vv();
        if !at.frontiers.iter().all(|id| have.includes_id(id)) {
            return Err(unknown());
        }
        let vv: VersionVector = self
            .doc
            .try_frontiers_to_vv(&at.frontiers)
            .map_err(replication)?
            .ok_or_else(unknown)?;
        let cut = self.doc.shallow_since_frontiers();
        if !cut.iter().all(|id| vv.includes_id(id)) {
            return Err(StoreError::Replication(
                "version is older than the compacted history".into(),
            ));
        }
        Ok(())
    }
}
