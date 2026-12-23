// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Templates (B51): blocks saved as a fragment and put in as copies,
//! and links between blocks, which a copy keeps among its own blocks.

use std::collections::HashMap;

use editor_model::{
    BlockDraft, BlockId, Document, IdSource, InlineText, Intent, Mark, Op, Selection, Transaction,
};

use crate::build::Builder;
use crate::embed::{insert_place, is_blank};
use crate::paste::place_copies;

/// A link to a block: its ID as a fragment, `#block-` and 32 hex
/// digits. A host with an address for the document puts that before it.
pub fn block_link(block: BlockId) -> String {
    format!("#block-{block}")
}

/// The block a link points at, when it is a link to a block: `#block-`
/// and 32 hex digits, with or without an address before it.
pub fn linked_block(link: &str) -> Option<BlockId> {
    let (_, id) = link.trim().rsplit_once("#block-")?;
    (id.len() == 32).then(|| id.parse().ok()).flatten()
}

/// Puts copies of `fragment`'s blocks in at the selection, as one undo
/// step: in place of an empty paragraph, otherwise after the block, or
/// the last selected one. They stay blocks of their own, where a paste
/// would put a single paragraph into the text. Every copy has a fresh
/// ID, what must not exist twice is cleared by its type (B25), and a
/// link from one of the blocks to another points at the copy.
pub fn insert_template(
    doc: &Document,
    selection: &Selection,
    fragment: &Document,
    ids: &mut dyn IdSource,
) -> Option<Transaction> {
    let target = insert_place(doc, selection)?.head()?.block;
    let parent = doc.parent(target);
    let base = doc.index_in_parent(target)? + 1;
    let mut build = Builder::new(doc);
    let (copies, caret) = place_copies(&mut build, fragment, parent, base, ids, true)?;
    let last = *copies.last()?;
    if is_blank(doc, target) {
        build.push(Op::RemoveBlock { id: target })?;
    }
    let selection = caret.unwrap_or_else(|| Selection::Blocks(vec![last]));
    Some(Transaction { ops: build.ops, selection: Some(selection), intent: Intent::Command })
}

/// Points `draft`'s links to blocks that were copied at their copies.
pub(crate) fn relink(draft: &mut BlockDraft, fresh: &HashMap<BlockId, BlockId>) {
    relink_text(&mut draft.text, fresh);
    if let Some(table) = &mut draft.table {
        table.cells.iter_mut().for_each(|(_, text)| relink_text(text, fresh));
    }
}

fn relink_text(text: &mut InlineText, fresh: &HashMap<BlockId, BlockId>) {
    let links: Vec<_> = text
        .spans()
        .filter_map(|(range, run)| {
            let to = fresh.get(&linked_block(run.marks.link.as_deref()?)?)?;
            Some((range, Mark::Link(block_link(*to))))
        })
        .collect();
    for (range, link) in links {
        // The range is the text's own, so this is never refused.
        let _ = text.add_mark(range, &link);
    }
}
