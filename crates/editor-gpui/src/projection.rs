// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What frames keep from each other: the rows in document order and
//! each drawn block's node, so that a frame redoes only what changed.
//!
//! Both are checked against the revisions the document stamps on a
//! block, and on its ancestors, whenever anything in it changes. A
//! node is reused while its block's revision and what it is drawn with
//! are the same, the current labels of its mentions among them. The rows are reused whole while no block was added,
//! removed or moved since they were listed; otherwise they are listed
//! again, reusing the rows under every block whose revision is the
//! same.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use editor_model::{Block, BlockId, Document, kinds};
use ui::SharedString;
use ui::base::text::editor_host::BlockNode;

use crate::colors::Highlights;
use crate::labels::{Labels, MentionKey, mentions_in};
use crate::nodes::node_for;
use crate::state::EditorState;

/// How much work the projection has done since the view was made.
/// Tests watch these to keep frames from redoing what did not change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProjectionCounts {
    /// Blocks turned into nodes.
    pub nodes: usize,
    /// Blocks whose children were listed again.
    pub subtrees: usize,
    /// Times the rows were listed again.
    pub orders: usize,
}

/// What a node was made from.
#[derive(Clone, PartialEq)]
struct Made {
    rev: u64,
    key: u64,
    number: u32,
    highlight: Highlights,
    hint: Option<SharedString>,
}

/// A node kept from an earlier frame: what it was made from, the
/// mentions in it with what their labels were stamped, and the node.
struct Kept {
    made: Made,
    mentions: Rc<[MentionKey]>,
    stamps: Vec<u64>,
    node: Rc<BlockNode>,
}

impl Kept {
    fn fresh(&self, made: &Made, labels: &Labels) -> bool {
        let stamps = self.mentions.iter().map(|key| labels.stamp(key));
        self.made == *made && stamps.eq(self.stamps.iter().copied())
    }
}

#[derive(Default)]
pub(crate) struct Projection {
    /// The store generation the cache was made under. A store swapped
    /// in through `EditorState::store_mut`, or a full read of the same
    /// store, starts a new generation whose revisions start again, so
    /// nothing kept from before it can be trusted. A change merged
    /// from another replica keeps the generation, and with it every
    /// node whose block it did not touch.
    generation: Option<u64>,
    /// The document revision the rows were last checked at.
    revision: u64,
    /// The state's count of changes made from outside it, as of then.
    outside: u64,
    collapsed: HashSet<BlockId>,
    order: Option<Rc<Vec<BlockId>>>,
    /// The rows under a block with children, itself first, and the
    /// block's revision when they were listed.
    subtrees: HashMap<BlockId, (u64, Rc<[BlockId]>)>,
    nodes: HashMap<BlockId, Kept>,
    counts: ProjectionCounts,
}

impl Projection {
    pub(crate) fn counts(&self) -> ProjectionCounts {
        self.counts
    }

    /// The blocks drawn as rows, in document order: all but those
    /// inside a collapsed toggle. The same as
    /// [`EditorState::visible_order`].
    pub(crate) fn order(&mut self, doc: &Document, state: &EditorState) -> Rc<Vec<BlockId>> {
        let generation = state.store.generation();
        if self.generation != Some(generation) || doc.revision() < self.revision {
            *self = Self { generation: Some(generation), counts: self.counts, ..Self::default() };
        }
        if state.collapsed != self.collapsed {
            self.collapsed = state.collapsed.clone();
            self.subtrees.clear();
            self.order = None;
        }
        let moved = state.outside != self.outside || state.shape_at > self.revision;
        (self.revision, self.outside) = (doc.revision(), state.outside);
        match &self.order {
            Some(order) if !moved => order.clone(),
            _ => {
                let order = Rc::new(self.list(doc));
                self.order = Some(order.clone());
                order
            }
        }
    }

    /// Lists the rows again, reusing those under unchanged blocks.
    fn list(&mut self, doc: &Document) -> Vec<BlockId> {
        self.counts.orders += 1;
        if self.subtrees.len() > doc.len() {
            self.subtrees.retain(|id, _| doc.contains(*id));
        }
        let mut out = Vec::with_capacity(doc.len());
        // Each open block: the parent, its next child, and where its
        // own rows start.
        let mut stack: Vec<(Option<BlockId>, usize, usize)> = vec![(None, 0, 0)];
        while let Some((parent, next, start)) = stack.last().copied() {
            let Some(id) = doc.children(parent).get(next).copied() else {
                stack.pop();
                if let Some(parent) = parent {
                    self.subtrees.insert(parent, (doc.rev(parent), out[start..].into()));
                }
                continue;
            };
            if let Some(top) = stack.last_mut() {
                top.1 += 1;
            }
            if doc.children(Some(id)).is_empty() {
                out.push(id);
                continue;
            }
            let rev = doc.rev(id);
            if let Some((made, rows)) = self.subtrees.get(&id)
                && *made == rev
            {
                out.extend_from_slice(rows);
                continue;
            }
            out.push(id);
            if self.collapsed.contains(&id) && doc.get(id).is_some_and(|b| b.kind.is(kinds::TOGGLE))
            {
                self.subtrees.insert(id, (rev, Rc::from([id])));
                continue;
            }
            self.counts.subtrees += 1;
            stack.push((Some(id), 0, out.len() - 1));
        }
        out
    }

    /// The node that draws `block`, made again only when the block or
    /// what it is drawn with changed, and the mentions in it.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn node(
        &mut self,
        doc: &Document,
        block: &Block,
        key: u64,
        number: u32,
        highlight: Highlights,
        hint: Option<SharedString>,
        labels: &Labels,
    ) -> (Rc<BlockNode>, Rc<[MentionKey]>) {
        let made = Made { rev: doc.rev(block.id), key, number, highlight, hint: hint.clone() };
        if let Some(kept) = self.nodes.get(&block.id)
            && kept.fresh(&made, labels)
        {
            return (kept.node.clone(), kept.mentions.clone());
        }
        self.counts.nodes += 1;
        if self.nodes.len() > 2 * doc.len() {
            self.nodes.retain(|id, _| doc.contains(*id));
        }
        let node = Rc::new(node_for(doc, block, key, number, highlight, hint.as_deref(), labels));
        // The same block at the same revision holds the same mentions.
        let mentions = match self.nodes.get(&block.id) {
            Some(kept) if kept.made.rev == made.rev => kept.mentions.clone(),
            _ => mentions_in(block).into(),
        };
        let stamps = mentions.iter().map(|key| labels.stamp(key)).collect();
        let kept = Kept { made, mentions: mentions.clone(), stamps, node: node.clone() };
        self.nodes.insert(block.id, kept);
        (node, mentions)
    }
}
