// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading a block's properties is total (B23): a declared property
//! reads as its stored value when that fits its definition, and as the
//! default otherwise, so a value from another app version or a damaged
//! document never fails a read.

use crate::{Block, BlockId, BlockSchema, Document, PropValue, Props};

/// A block together with its type's schema, for reading.
#[derive(Clone, Copy, Debug)]
pub struct BlockRef<'a> {
    block: &'a Block,
    schema: Option<&'a BlockSchema>,
}

impl<'a> BlockRef<'a> {
    pub fn new(block: &'a Block, schema: Option<&'a BlockSchema>) -> Self {
        Self { block, schema }
    }

    pub fn block(&self) -> &'a Block {
        self.block
    }

    /// The property `name`: the stored value when it fits the type's
    /// definition, or the definition's default when it is missing or
    /// does not fit. A property the type does not declare, or any of a
    /// type nobody registered, reads as stored.
    pub fn prop(&self, name: &str) -> Option<&'a PropValue> {
        let stored = self.block.props.get(name);
        let def = self.schema.and_then(|schema| schema.props.iter().find(|def| def.name == name));
        match def {
            Some(def) => Some(stored.filter(|value| def.fits(value)).unwrap_or(&def.default)),
            None => stored,
        }
    }

    /// The properties exactly as the document holds them.
    pub fn stored(&self) -> &'a Props {
        &self.block.props
    }
}

impl Document {
    /// The block `id` for total reads of its properties.
    pub fn block_ref(&self, id: BlockId) -> Option<BlockRef<'_>> {
        let block = self.get(id)?;
        Some(BlockRef::new(block, self.registry().get(&block.kind)))
    }
}
