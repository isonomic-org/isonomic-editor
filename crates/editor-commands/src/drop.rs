// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dropping blocks dragged by their handle somewhere else in the
//! document.

use editor_model::{BlockId, Document, Intent, Op, Selection, Transaction};

use crate::build::{Builder, targets};

/// Where dragged blocks go, beside or inside a block that stays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropPlace {
    /// Just before this block, as its sibling.
    Before(BlockId),
    /// Just after this block, as its sibling.
    After(BlockId),
    /// The first children of this block.
    Into(BlockId),
}

impl DropPlace {
    /// The block the place is next to or inside.
    pub fn block(self) -> BlockId {
        match self {
            DropPlace::Before(id) | DropPlace::After(id) | DropPlace::Into(id) => id,
        }
    }

    /// The parent the dropped blocks would have.
    fn parent(self, doc: &Document) -> Option<BlockId> {
        match self {
            DropPlace::Before(id) | DropPlace::After(id) => doc.parent(id),
            DropPlace::Into(id) => Some(id),
        }
    }
}

/// Whether the blocks a command would act on can be dropped at
/// `place`: the place's block is not one of them or inside one, and
/// the parent there takes each of them as a child.
pub fn can_drop(doc: &Document, selection: &Selection, place: DropPlace) -> bool {
    let blocks = targets(doc, selection);
    let anchor = place.block();
    if blocks.is_empty() || !doc.contains(anchor) {
        return false;
    }
    if blocks.iter().any(|id| *id == anchor || doc.is_ancestor(*id, anchor)) {
        return false;
    }
    let parent = place.parent(doc).and_then(|id| doc.get(id));
    blocks.iter().all(|id| match (parent, doc.get(*id)) {
        (Some(parent), Some(block)) => doc.registry().allows_child(&parent.kind, &block.kind),
        (None, Some(_)) => true,
        (_, None) => false,
    })
}

/// Moves the blocks a command acts on, with what is nested in them and
/// in their order, to `place`, as one transaction. They come out
/// selected. `None` when they cannot go there (see [`can_drop`]) or
/// would end up where they are. A column the blocks leave empty is
/// removed, and a list left with one column gives its blocks back.
pub fn move_blocks(doc: &Document, selection: &Selection, place: DropPlace) -> Option<Transaction> {
    if !can_drop(doc, selection, place) {
        return None;
    }
    let blocks = targets(doc, selection);
    let columns: Vec<BlockId> = blocks
        .iter()
        .filter_map(|id| doc.parent(*id))
        .filter(|parent| doc.get(*parent).is_some_and(|b| b.kind.is(editor_model::kinds::COLUMN)))
        .collect();
    let mut build = Builder::new(doc);
    let (first, rest) = blocks.split_first()?;
    match place {
        DropPlace::Before(anchor) => {
            let parent = build.doc.parent(anchor);
            let mut index = build.doc.index_in_parent(anchor)?;
            let same = build.doc.parent(*first) == parent;
            if same && build.doc.index_in_parent(*first)? < index {
                index -= 1;
            }
            build.push(Op::MoveBlock { id: *first, parent, index })?;
        }
        DropPlace::After(anchor) => build.move_after(*first, anchor)?,
        DropPlace::Into(anchor) => {
            build.push(Op::MoveBlock { id: *first, parent: Some(anchor), index: 0 })?
        }
    }
    let mut last = *first;
    for id in rest {
        build.move_after(*id, last)?;
        last = *id;
    }
    // A column the blocks left empty goes, and so does a list left
    // with one column.
    crate::columns::tidy(&mut build, &columns);
    let moved = build.doc.flat() != doc.flat()
        || blocks.iter().any(|id| build.doc.parent(*id) != doc.parent(*id));
    moved.then_some(Transaction {
        ops: build.ops,
        selection: Some(Selection::Blocks(blocks)),
        intent: Intent::Command,
    })
}
