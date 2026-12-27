// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Following a change to the tree's shape that came from outside a
//! transaction. The report names the blocks and parents involved; the
//! tree itself says where each of them is now, so the outcome does
//! not depend on the order or the completeness of the reported steps.

use std::collections::{HashMap, HashSet};

use editor_model::{BlockDraft, BlockId, Op};
use loro::{ContainerTrait as _, TreeDiffItem, TreeExternalDiff, TreeID, TreeParentId};

use super::Store;
use super::tally::Tally;
use crate::read::{self, Handles};

/// How many times the reported blocks are gone through to place the
/// ones whose parent comes later in the report.
const PASSES: usize = 8;

/// The parents whose order is checked, each once, in the order they
/// came up, so the changes are reported in the same order every time.
#[derive(Default)]
struct Parents {
    order: Vec<TreeParentId>,
    listed: HashSet<TreeParentId>,
}

impl Parents {
    fn insert(&mut self, parent: TreeParentId) {
        if self.listed.insert(parent) {
            self.order.push(parent);
        }
    }
}

impl Store {
    fn alive(&self, node: &TreeID) -> bool {
        !self.tree.is_node_deleted(node).unwrap_or(true)
    }

    /// Creates, moves and removes the reported blocks so that the
    /// snapshot matches the tree, then checks the order under every
    /// parent involved. `None` when the tree cannot be followed; the
    /// snapshot is then partly changed.
    pub(super) fn restructure(
        &mut self,
        steps: &[TreeDiffItem],
        changes: &mut Tally,
        gone: &mut HashSet<TreeID>,
    ) -> Option<()> {
        let mut touched = Parents::default();
        let mut hints: HashMap<TreeID, usize> = HashMap::new();
        let mut targets: Vec<TreeID> = Vec::new();
        let mut listed: HashSet<TreeID> = HashSet::new();
        for step in steps {
            if listed.insert(step.target) {
                targets.push(step.target);
            }
            match &step.action {
                TreeExternalDiff::Create { parent, index, .. } => {
                    touched.insert(*parent);
                    hints.insert(step.target, *index);
                }
                TreeExternalDiff::Move { parent, index, old_parent, .. } => {
                    touched.insert(*parent);
                    touched.insert(*old_parent);
                    hints.insert(step.target, *index);
                }
                TreeExternalDiff::Delete { old_parent, .. } => {
                    touched.insert(*old_parent);
                }
            }
        }

        // Blocks that are in the tree: new ones are created and known
        // ones go under their parent, before anything is removed, so a
        // block that left a removed parent is moved, not made again.
        let mut pending: Vec<TreeID> =
            targets.iter().copied().filter(|node| self.alive(node)).collect();
        for _ in 0..PASSES {
            let mut waiting = Vec::new();
            for node in pending {
                let hint = hints.get(&node).copied();
                if !self.settle(node, hint, changes, &mut touched)? {
                    waiting.push(node);
                }
            }
            pending = waiting;
            if pending.is_empty() {
                break;
            }
        }
        if !pending.is_empty() {
            return None;
        }

        // A block that left the tree and came back, alone or with a
        // block above it, has new objects behind it.
        for node in &targets {
            let Some(id) = self.by_node.get(node).copied() else { continue };
            if self.alive(node) {
                for under in self.snapshot.subtree(id) {
                    self.renew(under)?;
                }
            }
        }

        // Blocks that are no longer in the tree, with all under them.
        let mut removals = Vec::new();
        for node in &targets {
            let Some(id) = self.by_node.get(node).copied() else { continue };
            if self.alive(node) {
                continue;
            }
            for under in self.snapshot.subtree(id) {
                if let Some(block) = self.handles.remove(&under) {
                    self.by_node.remove(&block.node);
                    gone.insert(block.node);
                }
            }
            removals.push(Op::RemoveBlock { id });
        }
        // Together, so removing many blocks from a long list is not
        // one shift of the rest of the list per block.
        self.snapshot.apply_all(&removals).ok()?;
        for op in &removals {
            changes.record(op);
        }

        for parent in touched.order {
            self.reorder(parent, changes)?;
        }
        Some(())
    }

    /// Puts one block of the tree where the tree has it: `Some(false)`
    /// when its parent is not in the snapshot yet. A new block past
    /// the ceiling, or under one, counts as put: it stays out.
    fn settle(
        &mut self,
        node: TreeID,
        hint: Option<usize>,
        changes: &mut Tally,
        touched: &mut Parents,
    ) -> Option<bool> {
        let above = self.tree.parent(node)?;
        let parent = match above {
            TreeParentId::Root => None,
            TreeParentId::Node(at) => match self.by_node.get(&at) {
                Some(id) => Some(*id),
                None if self.held_out(node) => {
                    self.exact = false;
                    return Some(true);
                }
                None => return Some(false),
            },
            _ => return None,
        };
        let end = self.snapshot.children(parent).len();
        let index = hint.map_or(end, |hint| hint.min(end));
        let op = match self.by_node.get(&node).copied() {
            Some(id) if self.snapshot.parent(id) == parent => return Some(true),
            Some(id) => Op::MoveBlock { id, parent, index },
            None => {
                let meta = self.tree.get_meta(node).ok()?;
                let (id, kind, props, tunes, text) = read::node_of(&meta, &self.registry)?;
                if self.snapshot.contains(id) {
                    return None;
                }
                if read::past_ceiling(&meta, &self.registry, &self.limits) {
                    // Left out: places in the tree and the snapshot
                    // now differ.
                    self.exact = false;
                    return Some(true);
                }
                let block = BlockDraft::of_kind(id, kind)
                    .props(props)
                    .tunes(tunes)
                    .text(read::text_of(&text));
                self.handles.insert(id, Handles { node, meta, text });
                self.by_node.insert(node, id);
                self.ids.observe(id);
                Op::InsertBlock { parent, index, block }
            }
        };
        // Refused past the limit on blocks or depth or the ceiling on
        // what a block holds, among other reasons; below the ceiling
        // what a block holds is taken as the replica has it.
        self.snapshot.adopt(&op).ok()?;
        if let Op::InsertBlock { block, .. } = &op {
            self.read_whole(block.id);
            self.observe_table(block.id);
        }
        changes.record(&op);
        touched.insert(above);
        Some(true)
    }

    /// Fetches a block's objects again when the ones held went stale.
    fn renew(&mut self, id: BlockId) -> Option<()> {
        let held = self.handles.get_mut(&id)?;
        if held.text.is_deleted() || held.meta.is_deleted() {
            let meta = self.tree.get_meta(held.node).ok()?;
            let (.., text) = read::node_of(&meta, &self.registry)?;
            held.meta = meta;
            held.text = text;
        }
        Some(())
    }

    /// Makes the order under one parent the tree's order.
    fn reorder(&mut self, parent: TreeParentId, changes: &mut Tally) -> Option<()> {
        let block = match parent {
            TreeParentId::Root => None,
            // A parent that is gone has nothing to put in order.
            TreeParentId::Node(node) => match self.by_node.get(&node) {
                Some(id) => Some(*id),
                None => return Some(()),
            },
            _ => return Some(()),
        };
        let theirs = self.tree.children(parent).unwrap_or_default();
        // Blocks left out past the ceiling have no place here.
        let theirs: Vec<BlockId> = theirs
            .iter()
            .filter_map(|node| match self.by_node.get(node) {
                Some(id) => Some(Some(*id)),
                None if self.held_out(*node) => None,
                None => Some(None),
            })
            .collect::<Option<_>>()?;
        if self.snapshot.children(block) == theirs {
            return Some(());
        }
        if self.snapshot.children(block).len() != theirs.len() {
            return None;
        }
        for (index, id) in theirs.iter().enumerate() {
            if self.snapshot.children(block).get(index) == Some(id) {
                continue;
            }
            if self.snapshot.parent(*id) != block {
                return None;
            }
            let op = Op::MoveBlock { id: *id, parent: block, index };
            self.snapshot.apply(&op).ok()?;
            changes.record(&op);
        }
        (self.snapshot.children(block) == theirs).then_some(())
    }
}
