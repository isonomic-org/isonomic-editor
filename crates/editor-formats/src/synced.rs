// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Synced blocks where they are written out (B53): the copy a page
//! keeps, and a page with the shared content put in its place.

use std::borrow::Cow;

use editor_model::{BlockDraft, BlockId, Document, Op, Synced, Table, kinds, synced};

/// The start of a shared document, as the page keeps it: as many whole
/// top-level blocks as fit the limit, in canonical JSON. Empty when not
/// even the first fits.
pub fn synced_fallback(content: &Document) -> String {
    let head = |blocks| crate::to_json_head(content, blocks).to_string();
    let whole = head(usize::MAX);
    if whole.len() <= synced::MOST_FALLBACK_BYTES {
        return whole;
    }
    // More blocks are never fewer bytes: halve to the most that fit.
    let (mut fits, mut over) = (0, content.root().len());
    while over - fits > 1 {
        let middle = fits + (over - fits) / 2;
        match head(middle).len() <= synced::MOST_FALLBACK_BYTES {
            true => fits = middle,
            false => over = middle,
        }
    }
    if fits == 0 { String::new() } else { head(fits) }
}

/// The copy synced block `block` keeps, read as a document; `None` when
/// it has none that reads.
pub fn read_fallback(doc: &Document, block: BlockId) -> Option<Document> {
    let kept = Synced::of(doc.block_ref(block)?)?.fallback;
    if kept.is_empty() {
        return None;
    }
    crate::from_json(&kept, doc.registry().clone(), doc.limits().clone()).ok()
}

/// `doc` with every synced block replaced by the blocks it shows: what
/// `live` gives for its shared document's ID, or else the copy the page
/// keeps. For the forms people and other apps read; a synced block in a
/// shared document is left out. The blocks put in have IDs of their own.
pub fn expand_synced<'a>(
    doc: &'a Document,
    live: &dyn Fn(&str) -> Option<Document>,
) -> Cow<'a, Document> {
    let is_synced =
        |doc: &Document, id: BlockId| doc.get(id).is_some_and(|block| block.kind.is(kinds::SYNCED));
    let blocks = doc.flat();
    if !blocks.iter().any(|id| is_synced(doc, *id)) {
        return Cow::Borrowed(doc);
    }
    let mut out = Document::with_limits(doc.registry().clone(), doc.limits().clone());
    let mut next = blocks.iter().map(|id| id.0).max().unwrap_or(0);
    // Adds a copy of `from`'s block `id` as the last child of `parent`.
    // One a limit refuses is left out, with what is under it.
    let mut add = |from: &Document, id: BlockId, parent: Option<BlockId>, new: BlockId| {
        let block = from.get(id)?;
        let mut draft = BlockDraft::of_kind(new, block.kind.clone())
            .props(block.props.clone())
            .tunes(block.tunes.clone())
            .text(block.content.to_inline());
        draft.table = block.content.table().map(Table::to_draft);
        let index = out.children(parent).len();
        out.apply(&Op::InsertBlock { parent, index, block: draft }).ok()?;
        Some(new)
    };
    let mut placed = std::collections::HashSet::new();
    for id in blocks {
        let parent = doc.parent(id);
        if parent.is_some_and(|up| !placed.contains(&up)) {
            continue;
        }
        if !is_synced(doc, id) {
            placed.extend(add(doc, id, parent, id));
            continue;
        }
        let shared = doc.block_ref(id).and_then(Synced::of).map(|synced| synced.shared);
        let content = shared.and_then(|id| live(&id)).or_else(|| read_fallback(doc, id));
        let Some(content) = content else { continue };
        let mut copies = std::collections::HashMap::new();
        for id in content.flat().into_iter().filter(|id| !is_synced(&content, *id)) {
            let Some(new) = next.checked_add(1) else { break };
            next = new;
            let under = match content.parent(id) {
                None => parent,
                Some(up) => match copies.get(&up) {
                    Some(up) => Some(*up),
                    None => continue,
                },
            };
            if let Some(new) = add(&content, id, under, BlockId(new)) {
                copies.insert(id, new);
            }
        }
    }
    Cow::Owned(out)
}
