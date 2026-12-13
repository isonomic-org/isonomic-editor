// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A second replica of the same document in this process, and who
//! wrote what.

use editor_model::{BlockId, Position, is_grapheme_boundary};

use super::Store;
use crate::error::StoreError;

impl Store {
    /// A new replica of this document, as `replica`, with the same
    /// block types and limits, every table cell read. It holds what this
    /// one holds now and none of its undo history; the two are kept in
    /// step with [`Store::export_since`] and [`Store::import`] like any
    /// two replicas. Each replica keeps its own undo history, so the
    /// edits made through one are undone apart from the other's.
    ///
    /// `replica` must be unique among the replicas that will ever edit
    /// this document. A normalizer is not copied: set one on the new
    /// replica with [`Store::set_normalizer`].
    pub fn fork(&self, replica: u64) -> Result<Store, StoreError> {
        let bytes = self.export_snapshot()?;
        let mut fork =
            Store::open_with_limits(self.registry.clone(), replica, &bytes, self.limits.clone())?;
        fork.read_all();
        Ok(fork)
    }

    /// The replica that wrote the character just after `at`, or `None`
    /// when the block is gone, has no text there, or `at` is not on a
    /// grapheme boundary.
    pub fn author_at(&self, at: Position) -> Option<u64> {
        let text = self.snapshot.get(at.block)?.content.text();
        if at.offset >= text.len() || !is_grapheme_boundary(text, at.offset) {
            return None;
        }
        let chars = text.get(..at.offset)?.chars().count();
        self.handles.get(&at.block)?.text.get_editor_at_unicode_pos(chars)
    }

    /// The replica that created a block, or `None` when it is not in
    /// the snapshot.
    pub fn block_author(&self, id: BlockId) -> Option<u64> {
        self.snapshot.get(id)?;
        Some(self.handles.get(&id)?.node.peer)
    }

    /// Every replica that wrote some of the text of `block`, in the
    /// order their first character appears. Empty when the block is
    /// gone or has no text.
    pub fn text_authors(&self, block: BlockId) -> Vec<u64> {
        let Some(found) = self.snapshot.get(block) else { return Vec::new() };
        let Some(handles) = self.handles.get(&block) else { return Vec::new() };
        let mut out = Vec::new();
        for index in 0..found.content.text().chars().count() {
            if let Some(peer) = handles.text.get_editor_at_unicode_pos(index)
                && !out.contains(&peer)
            {
                out.push(peer);
            }
        }
        out
    }
}
