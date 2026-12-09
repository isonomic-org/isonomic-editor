// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading a block's properties is total (B23): a declared property
//! reads as its stored value when that fits its definition, and as the
//! default otherwise, so a value from another app version or a damaged
//! document never fails a read.

use crate::{Block, BlockId, BlockSchema, Content, Document, PropValue, Props};

/// A block together with its type's schema, for reading.
#[derive(Clone, Debug)]
pub struct BlockRef<'a> {
    block: &'a Block,
    schema: Option<&'a BlockSchema>,
    /// The properties after migration, for a block of an older version.
    migrated: Option<Props>,
}

impl<'a> BlockRef<'a> {
    #[doc(hidden)]
    pub fn new(block: &'a Block, schema: Option<&'a BlockSchema>) -> Self {
        Self { block, schema, migrated: None }
    }

    pub fn block(&self) -> &'a Block {
        self.block
    }

    /// The property `name`, after migration for a block of an older
    /// version (B28): the value when it fits the type's definition, or
    /// the definition's default when it is missing or does not fit. A
    /// property the type does not declare, or any of a type nobody
    /// registered, reads as it is.
    pub fn prop(&self, name: &str) -> Option<&PropValue> {
        let props = self.migrated.as_ref().unwrap_or(&self.block.props);
        let stored = props.get(name);
        let def = self.schema.and_then(|schema| schema.props.iter().find(|def| def.name == name));
        match def {
            Some(def) => Some(stored.filter(|value| def.fits(value)).unwrap_or(&def.default)),
            None => stored,
        }
    }

    /// The properties exactly as the document holds them, before any
    /// migration.
    pub fn stored(&self) -> &'a Props {
        &self.block.props
    }
}

impl Document {
    /// The block `id` for total reads of its properties.
    pub fn block_ref(&self, id: BlockId) -> Option<BlockRef<'_>> {
        let block = self.get(id)?;
        let mut read = BlockRef::new(block, self.registry().get(&block.kind));
        read.migrated = self.migrated(id);
        Some(read)
    }
}

impl Document {
    /// Whether the editor edits the text of block `id`: it exists, its
    /// type is registered and it holds text (`Registry::edits_text`).
    pub fn edits_text(&self, id: BlockId) -> bool {
        self.get(id).is_some_and(|block| self.registry().edits_text(block))
    }

    /// The content of block `id` as the editor works with it: the
    /// block's own, or no text for a block of a type nobody registered,
    /// whose stored text is kept but never edited.
    pub fn editable(&self, id: BlockId) -> Option<&Content> {
        static NO_TEXT: Content = Content::None;
        let block = self.get(id)?;
        Some(if self.registry().is_known(&block.kind) { &block.content } else { &NO_TEXT })
    }
}
