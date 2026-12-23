// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Synced blocks in the page (B53): moving blocks into a shared
//! document, placing one, and taking one apart again. What happens
//! inside a shared document is done by the other commands, on it.

use editor_model::{
    BlockDraft, BlockId, BlockKind, Document, IdSource, Intent, Op, Selection, Synced, Transaction,
    kinds, synced,
};

use crate::build::{Builder, targets};
use crate::embed::insert_place;
use crate::paste::place_copies;

/// The blocks a selection touches, with what is nested in them, as what
/// a new shared document is to hold. `None` when there are none, or one
/// of them is or holds a synced block: a shared document holds no other.
pub fn blocks_to_share(doc: &Document, selection: &Selection) -> Option<Document> {
    let blocks = targets(doc, selection);
    let synced = |id: BlockId| doc.get(id).is_some_and(|block| block.kind.is(kinds::SYNCED));
    if blocks.iter().flat_map(|id| doc.subtree(*id)).any(synced) {
        return None;
    }
    crate::copy_fragment(doc, &Selection::Blocks(blocks))
}

/// Puts a synced block showing `placed` where the blocks the selection
/// touches are, and takes them away, as one undo step. It comes out
/// selected. `None` when [`blocks_to_share`] says no.
pub fn turn_into_synced(
    doc: &Document,
    selection: &Selection,
    placed: &Synced,
    ids: &mut dyn IdSource,
) -> Option<Transaction> {
    if !knows(doc, placed) || blocks_to_share(doc, selection).is_none() {
        return None;
    }
    let blocks = targets(doc, selection);
    let first = *blocks.first()?;
    let mut build = Builder::new(doc);
    let id = ids.next_id();
    let block = BlockDraft::new(id, kinds::SYNCED).props(placed.to_props());
    let (parent, index) = (doc.parent(first), doc.index_in_parent(first)?);
    build.push(Op::InsertBlock { parent, index, block })?;
    build.stamp(id)?;
    for id in blocks {
        build.push(Op::RemoveBlock { id })?;
    }
    let selection = Some(Selection::Blocks(vec![id]));
    Some(Transaction { ops: build.ops, selection, intent: Intent::Command })
}

/// Puts another synced block showing `placed` in at the selection, as
/// [`crate::insert_embed`] puts an embed.
pub fn insert_synced(
    doc: &Document,
    selection: &Selection,
    placed: &Synced,
    ids: &mut dyn IdSource,
) -> Option<Transaction> {
    if !knows(doc, placed) {
        return None;
    }
    let at = insert_place(doc, selection)?;
    crate::insert_block(doc, &at, kinds::SYNCED, &placed.to_props(), ids)
}

/// Puts copies of `content`'s blocks, with fresh IDs, in the place of
/// synced block `block`, as one undo step: from then on they are the
/// page's own. An empty `content` leaves an empty paragraph.
pub fn unsync(
    doc: &Document,
    block: BlockId,
    content: &Document,
    ids: &mut dyn IdSource,
) -> Option<Transaction> {
    doc.get(block).filter(|block| block.kind.is(kinds::SYNCED))?;
    let (parent, index) = (doc.parent(block), doc.index_in_parent(block)?);
    let mut build = Builder::new(doc);
    let content = crate::restrict_fragment(content, &|kind| kind != kinds::SYNCED);
    let (mut copies, _) = place_copies(&mut build, &content, parent, index + 1, ids, true)?;
    if copies.is_empty() {
        let id = ids.next_id();
        let block = BlockDraft::new(id, kinds::PARAGRAPH);
        build.push(Op::InsertBlock { parent, index: index + 1, block })?;
        copies.push(id);
    }
    build.push(Op::RemoveBlock { id: block })?;
    let selection = Some(Selection::Blocks(copies));
    Some(Transaction { ops: build.ops, selection, intent: Intent::Command })
}

fn knows(doc: &Document, placed: &Synced) -> bool {
    synced::is_shared_id(&placed.shared) && doc.registry().is_known(&BlockKind::new(kinds::SYNCED))
}
