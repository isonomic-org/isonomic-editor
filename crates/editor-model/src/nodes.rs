// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The table of a document's blocks.

use std::collections::HashMap;
use std::sync::Arc;

use crate::{Block, BlockId};

#[derive(Clone)]
pub(crate) struct Node {
    pub block: Arc<Block>,
    pub parent: Option<BlockId>,
    pub rev: u64,
    /// The block came in without a value nested past the limit
    /// ([`crate::Limits::value_depth`]) that its source held.
    pub dropped: bool,
}

/// How many pieces the node table is split into. A snapshot shares
/// every piece with the one it was cloned from, and an edit copies
/// only the piece it touches, so a transaction costs the same whether
/// or not a reader is holding the previous snapshot.
const SHARDS: usize = 1024;

#[derive(Clone)]
pub(crate) struct Nodes {
    shards: Vec<Arc<HashMap<BlockId, Node>>>,
    len: usize,
}

impl Nodes {
    pub fn new() -> Self {
        Self { shards: (0..SHARDS).map(|_| Arc::default()).collect(), len: 0 }
    }

    fn shard(id: &BlockId) -> usize {
        let folded = (id.0 ^ (id.0 >> 64)) as u64;
        (folded.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 54) as usize % SHARDS
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn get(&self, id: &BlockId) -> Option<&Node> {
        self.shards[Self::shard(id)].get(id)
    }

    pub fn get_mut(&mut self, id: &BlockId) -> Option<&mut Node> {
        let shard = &mut self.shards[Self::shard(id)];
        if !shard.contains_key(id) {
            return None;
        }
        Arc::make_mut(shard).get_mut(id)
    }

    pub fn contains_key(&self, id: &BlockId) -> bool {
        self.get(id).is_some()
    }

    pub fn insert(&mut self, id: BlockId, node: Node) {
        if Arc::make_mut(&mut self.shards[Self::shard(&id)]).insert(id, node).is_none() {
            self.len += 1;
        }
    }

    pub fn remove(&mut self, id: &BlockId) -> Option<Node> {
        if !self.contains_key(id) {
            return None;
        }
        self.len -= 1;
        Arc::make_mut(&mut self.shards[Self::shard(id)]).remove(id)
    }
}
