// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Many blocks inserted or removed one after another in the same list,
//! as a paste of many blocks into a long document and its undo do.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::Inner;
use crate::{BlockId, Document, ModelError, Op};

/// The lists a run of insertions has split where it inserts: such a
/// list keeps the blocks before the place, and its tail here the ones
/// after it, so a block inserted at the place is pushed instead of
/// shifting the rest of the list. A run of removals leaves the blocks
/// it removed in their lists until it ends, then takes them all out
/// in one pass over each list.
#[derive(Clone, Default)]
pub(super) struct Gaps {
    open: Option<Run>,
    tails: HashMap<Option<BlockId>, Vec<BlockId>>,
    removed: HashMap<Option<BlockId>, HashSet<BlockId>>,
}

#[derive(Clone, Copy, PartialEq)]
enum Run {
    Inserts,
    Removals,
}

impl Gaps {
    /// How many blocks of the list under `parent` wait in its tail.
    pub(super) fn held(&self, parent: Option<BlockId>) -> usize {
        self.tails.get(&parent).map_or(0, Vec::len)
    }
}

impl Document {
    /// Applies `ops` in order, as [`Document::apply`] would one at a
    /// time, up to the first one refused: the ones before it stay
    /// applied, and its place in `ops` comes back with the error.
    /// Blocks inserted one after another into the same list take time
    /// in proportion to how many there are, where one at a time each
    /// shifts the rest of the list.
    #[doc(hidden)]
    pub fn apply_all(&mut self, ops: &[Op]) -> Result<(), (usize, ModelError)> {
        let mut result = Ok(());
        for (at, op) in ops.iter().enumerate() {
            let run = match op {
                Op::InsertBlock { .. } => Some(Run::Inserts),
                Op::RemoveBlock { .. } => Some(Run::Removals),
                _ => None,
            };
            if self.inner.gaps.open != run {
                self.close_gaps();
                Arc::make_mut(&mut self.inner).gaps.open = run;
            }
            if let Err(error) = self.apply(op) {
                result = Err((at, error));
                break;
            }
        }
        self.close_gaps();
        result
    }

    /// Puts every tail back at the end of its list.
    fn close_gaps(&mut self) {
        if self.inner.gaps.open.is_none() {
            return;
        }
        let inner = Arc::make_mut(&mut self.inner);
        inner.gaps.open = None;
        for (parent, mut tail) in std::mem::take(&mut inner.gaps.tails) {
            inner.children_mut(parent).append(&mut tail);
        }
        for (parent, gone) in std::mem::take(&mut inner.gaps.removed) {
            // A list under a block removed itself went with it.
            if parent.is_none_or(|id| inner.nodes.contains_key(&id)) {
                inner.children_mut(parent).retain(|id| !gone.contains(id));
            }
        }
    }
}

impl Inner {
    /// Puts a new block at `index` in the list under `parent`, which
    /// has been checked to exist and to reach that far.
    pub(super) fn insert_child(&mut self, parent: Option<BlockId>, index: usize, id: BlockId) {
        if self.gaps.open != Some(Run::Inserts) {
            self.children_mut(parent).insert(index, id);
            return;
        }
        let held = self.gaps.tails.remove(&parent);
        let list = self.children_mut(parent);
        if let Some(mut tail) = held {
            if index == list.len() {
                list.push(id);
                self.gaps.tails.insert(parent, tail);
                return;
            }
            // Somewhere else in the list: it is whole again first.
            list.append(&mut tail);
        }
        if index == list.len() {
            list.push(id);
        } else {
            let tail = list.split_off(index);
            list.push(id);
            self.gaps.tails.insert(parent, tail);
        }
    }
}

impl Inner {
    /// Takes the block out of the list under `parent`.
    pub(super) fn remove_child(&mut self, parent: Option<BlockId>, id: BlockId) {
        if self.gaps.open == Some(Run::Removals) {
            self.gaps.removed.entry(parent).or_default().insert(id);
        } else {
            super::detach(self.children_mut(parent), &id);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use crate::{BlockDraft, BlockId, Document, Op, Registry, kinds};

    fn insert(parent: Option<u128>, index: usize, id: u128) -> Op {
        Op::InsertBlock {
            parent: parent.map(BlockId),
            index,
            block: BlockDraft::new(BlockId(id), kinds::PARAGRAPH),
        }
    }

    fn ids(doc: &Document, parent: Option<u128>) -> Vec<u128> {
        doc.children(parent.map(BlockId)).iter().map(|id| id.0).collect()
    }

    #[test]
    fn a_run_ends_as_one_at_a_time_would() {
        let mut base = Document::new(Arc::new(Registry::new()));
        for id in 1..=4 {
            base.apply(&insert(None, base.root().len(), id)).unwrap();
        }
        // Into the middle, then nested under the new blocks, then
        // elsewhere in the same lists, and a removal between.
        let ops = vec![
            insert(None, 1, 10),
            insert(None, 2, 11),
            insert(Some(10), 0, 20),
            insert(None, 3, 12),
            insert(Some(10), 1, 21),
            insert(Some(10), 0, 22),
            insert(None, 0, 13),
            insert(None, 8, 14),
            Op::RemoveBlock { id: BlockId(3) },
            Op::RemoveBlock { id: BlockId(20) },
            Op::RemoveBlock { id: BlockId(12) },
            insert(None, 2, 15),
            insert(None, 3, 16),
        ];
        let mut one = base.clone();
        for op in &ops {
            one.apply(op).unwrap();
        }
        let mut all = base.clone();
        all.apply_all(&ops).unwrap();
        assert_eq!(ids(&all, None), ids(&one, None));
        assert_eq!(ids(&all, Some(10)), vec![22, 21]);
        assert_eq!(all.flat(), one.flat());
        assert_eq!(ids(&base, None), vec![1, 2, 3, 4], "the original is untouched");
    }

    #[test]
    fn a_refused_op_stops_the_run_where_it_is() {
        let mut doc = Document::new(Arc::new(Registry::new()));
        doc.apply(&insert(None, 0, 1)).unwrap();
        let ops = vec![insert(None, 0, 10), insert(None, 1, 11), insert(None, 9, 12)];
        assert_eq!(doc.apply_all(&ops).map_err(|(at, _)| at), Err(2));
        assert_eq!(ids(&doc, None), vec![10, 11, 1]);
        assert!(doc.apply(&insert(None, 3, 13)).is_ok(), "the lists are whole again");
    }

    #[test]
    fn a_run_of_removals_takes_out_nested_blocks_too() {
        let mut doc = Document::new(Arc::new(Registry::new()));
        let ops = vec![insert(None, 0, 1), insert(Some(1), 0, 2), insert(None, 1, 3)];
        doc.apply_all(&ops).unwrap();
        let gone = [2, 1].map(|id| Op::RemoveBlock { id: BlockId(id) });
        doc.apply_all(&gone).unwrap();
        assert_eq!(ids(&doc, None), vec![3]);
        assert_eq!(doc.len(), 1);
        let again = Op::RemoveBlock { id: BlockId(1) };
        assert_eq!(doc.apply_all(&[again]).map_err(|(at, _)| at), Err(0));
    }
}
