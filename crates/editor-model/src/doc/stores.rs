// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a store calls to bring a document in line with its replica.

use std::sync::Arc;

use super::shape;
use crate::nesting::{trim_props, trim_text};
use crate::{BlockId, BlockKind, Content, ContentKind, Document, InlineText, ModelError, Op};

impl Document {
    /// Takes in one operation a store read back from its replica: what
    /// a new block holds is taken as it is, past a content limit or
    /// not, up to the ceiling ([`crate::Limits::ceiling`]). Meant for stores;
    /// editing goes through [`Document::apply`].
    #[doc(hidden)]
    pub fn adopt(&mut self, op: &Op) -> Result<(), ModelError> {
        self.check(op)?;
        match op {
            Op::InsertBlock { block, .. } => {
                let revision = self.inner.revision;
                let table = block.table.as_ref();
                let (registry, text) = (&self.inner.registry, block.text.clone());
                let content = shape(registry, &block.kind, &block.props, text, table, revision);
                self.ceiling(&content, &block.props, &block.tunes)?;
                // Measured against the ceiling as the replica holds
                // it; a value nested past the limit is then left out.
                if let Some(fitted) = self.fitted(op) {
                    self.perform(&fitted)?;
                    self.set_dropped(block.id, true);
                    return Ok(());
                }
            }
            Op::RemoveBlock { .. } | Op::MoveBlock { .. } | Op::SetKind { .. } => {}
            // Edits of content are bound as edits made here.
            _ => self.bounds(op)?,
        }
        self.perform(op)
    }

    /// Whether the block came in without a value nested past the
    /// limit that its source held.
    pub(crate) fn dropped(&self, id: BlockId) -> bool {
        self.inner.nodes.get(&id).is_some_and(|node| node.dropped)
    }

    pub(crate) fn set_dropped(&mut self, id: BlockId, dropped: bool) {
        if self.dropped(id) != dropped
            && let Some(node) = Arc::make_mut(&mut self.inner).nodes.get_mut(&id)
        {
            node.dropped = dropped;
        }
    }

    /// Overwrites a block's text with what a store read back. Meant
    /// for stores; editing goes through [`Document::apply`].
    #[doc(hidden)]
    pub fn set_text(&mut self, id: BlockId, mut text: InlineText) -> Result<(), ModelError> {
        if !self.contains(id) {
            return Err(ModelError::UnknownBlock(id));
        }
        if trim_text(&mut text, self.inner.limits.value_depth) {
            self.set_dropped(id, true);
        }
        let inner = Arc::make_mut(&mut self.inner);
        inner.revision += 1;
        let (registry, revision) = (inner.registry.clone(), inner.revision);
        let block = inner.block_mut(id);
        // A table has no text of its own to overwrite.
        if !matches!(block.content, Content::Table(_)) {
            block.content =
                shape(&registry, &block.kind.clone(), &block.props, text, None, revision);
        }
        inner.touch(id);
        Ok(())
    }

    /// Replaces a block's type, properties, tunes and text with what a
    /// store read back, and reports whether anything differed. The
    /// block holds what the store holds, past a content limit or not
    /// ([`Document::over_limit`] tells), and is refused, unchanged,
    /// past the ceiling ([`crate::Limits::ceiling`]). Meant for stores;
    /// editing goes through [`Document::apply`].
    #[doc(hidden)]
    pub fn refresh(
        &mut self,
        id: BlockId,
        kind: BlockKind,
        mut props: crate::Props,
        mut tunes: crate::Props,
        mut text: InlineText,
    ) -> Result<bool, ModelError> {
        let old = self.get(id).ok_or(ModelError::UnknownBlock(id))?;
        // Measured against the ceiling as the replica holds it (an
        // atom's attributes do not count); a value nested past the
        // limit is then left out.
        let limit = self.inner.limits.value_depth;
        let deep_text = trim_text(&mut text, limit);
        let content = match &old.content {
            // A table's rows, columns and cells are not read here.
            Content::Table(table)
                if self.inner.registry.content(&kind) == ContentKind::Table
                    && !props.contains_key(super::TABLE_KEY) =>
            {
                Content::Table(table.clone())
            }
            _ => shape(&self.inner.registry, &kind, &props, text, None, self.inner.revision),
        };
        self.ceiling(&content, &props, &tunes)?;
        let dropped = trim_props(&mut props, limit) | trim_props(&mut tunes, limit) | deep_text;
        let flag = dropped != self.dropped(id);
        let same = old.kind == kind && old.props == props && old.tunes == tunes;
        // A table kept as it was is the same table: comparing would
        // walk every cell.
        let kept = match (&old.content, &content) {
            (Content::Table(old), Content::Table(new)) => Arc::ptr_eq(old, new),
            (old, new) => old == new,
        };
        if same && kept && !flag {
            return Ok(false);
        }
        self.set_dropped(id, dropped);
        let inner = Arc::make_mut(&mut self.inner);
        inner.revision += 1;
        let before = inner.filled_of(id);
        let block = inner.block_mut(id);
        (block.kind, block.props, block.tunes, block.content) = (kind, props, tunes, content);
        inner.recount(before, id);
        inner.touch(id);
        Ok(true)
    }
}
