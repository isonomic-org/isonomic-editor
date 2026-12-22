// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Version history: checkpoints, a past version opened read-only, the
//! difference between two versions, restoring one, and compaction.

use editor_model::{Changes, Document, is_grapheme_boundary};
use loro::{ExportMode, Frontiers, VersionVector};

use super::{Step, Store};
use crate::error::{StoreError, replication};

/// A version of the document to come back to: the point its history
/// had reached. Its bytes are small and may be kept anywhere.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checkpoint(Vec<u8>);

impl Checkpoint {
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// A checkpoint from bytes written by [`Checkpoint::as_bytes`].
    /// `None` when they are damaged.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        Frontiers::decode(bytes).ok().map(|_| Self(bytes.to_vec()))
    }

    fn frontiers(&self) -> Result<Frontiers, StoreError> {
        Frontiers::decode(&self.0).map_err(replication)
    }
}

impl Store {
    /// Everything a replica at `version` is missing, as
    /// [`Store::export_since`] gives it. When the history it lacks was
    /// compacted away here, the whole document: a replica that holds
    /// nothing yet can open from that, and one that holds edits older
    /// than the cut is refused by its own import.
    pub(crate) fn export_from(&self, version: &VersionVector) -> Result<Vec<u8>, StoreError> {
        let cut = VersionVector::from_im_vv(&self.doc.shallow_since_vv());
        if !version.includes_vv(&cut) {
            return self.export_snapshot();
        }
        self.doc.export(ExportMode::updates(version)).map_err(replication)
    }

    /// The version the document is at now.
    pub fn checkpoint(&self) -> Checkpoint {
        Checkpoint(self.doc.oplog_frontiers().encode())
    }

    /// The document as it was at `checkpoint`, every table cell read.
    /// It is a snapshot: nothing can edit it. Fails when the version is
    /// not in this replica's history, or is at or before the point the
    /// history was compacted to.
    pub fn checkout(&self, checkpoint: &Checkpoint) -> Result<Document, StoreError> {
        let frontiers = checkpoint.frontiers()?;
        let at = std::borrow::Cow::Borrowed(&frontiers);
        // A compacted document can give only the state at a version
        // after its cut, not the history up to it.
        let bytes = (self.doc.export(ExportMode::SnapshotAt { version: at.clone() }))
            .or_else(|_| self.doc.export(ExportMode::StateOnly(Some(at))))
            .map_err(replication)?;
        let mut past = Store::open_with_limits(
            self.registry.clone(),
            self.doc.peer_id(),
            &bytes,
            self.limits.clone(),
        )?;
        past.read_all();
        Ok(past.snapshot())
    }

    /// Makes the document as it was at `checkpoint` again, as one undo
    /// step that syncs like any edit. Blocks removed since come back
    /// with their IDs; blocks added since go.
    pub fn restore(&mut self, checkpoint: &Checkpoint) -> Result<Changes, StoreError> {
        let frontiers = checkpoint.frontiers()?;
        self.read_all();
        let old = self.snapshot.clone();
        let version = self.doc.oplog_vv();
        let mut failed = None;
        let changes = self.observe(|store| {
            if let Err(error) = store.doc.revert_to(&frontiers) {
                failed = Some(replication(error));
            }
            store.doc.commit();
            store.doc.oplog_vv() != version
        });
        if let Some(error) = failed {
            self.rebuild();
            return Err(error);
        }
        let changes = self.repair(changes);
        let changes = self.with_text(&old, changes);
        if self.doc.oplog_vv() != version {
            self.undone.clear();
            self.joint.cut();
            self.step_commits += 1;
            self.steps.push_back(Step {
                commits: 1,
                intent: editor_model::Intent::Command,
                before: None,
                after: None,
                at: self.joint.step(),
            });
        }
        Ok(changes)
    }

    /// Trims the history before `checkpoint`, keeping the document as
    /// it is, so the saved bytes stay near the size of the document
    /// itself. `known` holds the version of every other replica that
    /// may still send edits: a compacted document cannot merge an edit
    /// older than the cut, so nothing is trimmed, and an error comes
    /// back, unless each is at or past it. The undo history is cleared;
    /// block IDs are still never reused.
    pub fn compact(
        &mut self,
        checkpoint: &Checkpoint,
        known: &[Vec<u8>],
    ) -> Result<(), StoreError> {
        let frontiers = checkpoint.frontiers()?;
        let ours = self.doc.oplog_vv();
        for id in frontiers.iter() {
            if !ours.includes_id(id) {
                return Err(StoreError::Replication("checkpoint is not in this history".into()));
            }
            for version in known {
                let version = VersionVector::decode(version).map_err(replication)?;
                if !version.includes_id(id) {
                    return Err(StoreError::Replication("a replica is behind the cut".into()));
                }
            }
        }
        let bytes = self
            .doc
            .export(ExportMode::ShallowSnapshot(std::borrow::Cow::Borrowed(&frontiers)))
            .map_err(replication)?;
        let mut fresh = Store::open_with_limits(
            self.registry.clone(),
            self.doc.peer_id(),
            &bytes,
            self.limits.clone(),
        )?;
        fresh.read_all();
        // Blocks deleted before the cut are gone from the history, so the
        // IDs given out so far are carried over, not read again.
        fresh.ids = self.ids.clone();
        fresh.normalizer = self.normalizer.take();
        *self = fresh;
        Ok(())
    }
}

/// What changed from `old` to `new`, two versions of one document:
/// blocks added, removed, moved (to another parent or place among its
/// siblings) and changed, and for each changed block whose text
/// differs, the span of its new text that covers what changed, on
/// grapheme boundaries.
pub fn diff(old: &Document, new: &Document) -> Changes {
    let mut changes = Changes::default();
    let old_ids = old.flat();
    let new_ids = new.flat();
    for id in &new_ids {
        let Some(after) = new.get(*id) else { continue };
        let Some(before) = old.get(*id) else {
            changes.added.push(*id);
            continue;
        };
        let place = |doc: &Document| {
            let parent = doc.parent(*id);
            (parent, doc.children(parent).iter().position(|b| b == id))
        };
        if place(old) != place(new) {
            changes.moved.push(*id);
        }
        if before != after {
            changes.changed.push(*id);
            let (was, now) = (before.content.text(), after.content.text());
            if was != now {
                changes.text.push((*id, span(was, now)));
            }
        }
    }
    changes.removed = old_ids.into_iter().filter(|id| new.get(*id).is_none()).collect();
    changes
}

/// The span of `now` outside the text it shares with `was` at both
/// ends, widened to grapheme boundaries.
fn span(was: &str, now: &str) -> std::ops::Range<usize> {
    let prefix = (was.char_indices().zip(now.char_indices()))
        .take_while(|((_, a), (_, b))| a == b)
        .last()
        .map_or(0, |((i, c), _)| i + c.len_utf8());
    let most = was.len().min(now.len()) - prefix;
    let suffix = (was[prefix..].chars().rev().zip(now[prefix..].chars().rev()))
        .take_while(|(a, b)| a == b)
        .map(|(c, _)| c.len_utf8())
        .scan(0, |sum, len| {
            *sum += len;
            Some(*sum)
        })
        .take_while(|sum| *sum <= most)
        .last()
        .unwrap_or(0);
    let mut start = prefix;
    while start > 0 && !is_grapheme_boundary(now, start) {
        start -= 1;
    }
    let mut end = now.len() - suffix;
    while end < now.len() && !is_grapheme_boundary(now, end) {
        end += 1;
    }
    start..end.max(start)
}
