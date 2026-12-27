// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;

use editor_model::{
    BlockDraft, BlockId, BlockKind, Content, Document, IdSource, Intent, Op, Props, Selection,
    Table, Transaction, kinds,
};

use crate::build::{
    Builder, caret_after_insert, content, delete_range, ordered, replace_op, targets,
};

/// Whether text pasted at the selection goes in as it is written: when
/// the selection starts in a block that holds plain text, such as a
/// code block, no Markdown is read and no block is made.
pub fn pastes_as_written(doc: &Document, selection: &Selection) -> bool {
    ordered(doc, selection)
        .is_some_and(|(start, _)| matches!(content(doc, start.block), Some(Content::Plain(_))))
}

/// Pastes `text` at the selection as it is written, line breaks
/// included, replacing the selection if it is a range. Line ends are
/// made `\n`. Text longer than the paste limit is refused, and so is
/// text that would take the block past its text limit.
pub fn paste_as_written(doc: &Document, selection: &Selection, text: &str) -> Option<Transaction> {
    if text.len() > doc.limits().paste_bytes {
        return None;
    }
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut tx = crate::insert_text(doc, selection, &text, None)?;
    tx.intent = Intent::Paste;
    Some(tx)
}

/// Pastes a fragment at the selection. One childless text block goes
/// in as text; anything else goes in as blocks, with fresh IDs: before
/// the current block when the caret is at the start of its text, and
/// after it otherwise. An empty paragraph is replaced by them.
pub fn insert_fragment(
    doc: &Document,
    selection: &Selection,
    fragment: &Document,
    ids: &mut dyn IdSource,
) -> Option<Transaction> {
    let (start, end) = ordered(doc, selection)?;
    let mut build = Builder::new(doc);
    delete_range(&mut build, start, end)?;
    let target = start.block;
    let single = match fragment.root() {
        [only] => fragment.get(*only).filter(|block| block.children.is_empty()),
        _ => None,
    };
    if let Some(block) = single.filter(|block| doc.registry().edits_text(block)) {
        let with = block.content.to_inline();
        let old_len = content(&build.doc, target).map_or(0, Content::len);
        build.push(replace_op(&build.doc, target, start.offset..start.offset, with)?)?;
        let offset = caret_after_insert(&build.doc, target, start.offset, old_len);
        let caret = Selection::caret(target, offset);
        return Some(Transaction { ops: build.ops, selection: Some(caret), intent: Intent::Paste });
    }
    let parent = build.doc.parent(target);
    // At the start of a block with text, the blocks go in where the
    // caret is: before it, so a cut and paste puts the blocks back where
    // they were cut.
    let before = start.offset == 0
        && content(&build.doc, target).is_some_and(|text| text.has_text() && !text.is_empty());
    let base = build.doc.index_in_parent(target)? + usize::from(!before);
    let (copies, caret) = place_copies(&mut build, fragment, parent, base, ids, false)?;
    if crate::embed::is_blank(&build.doc, target) && !copies.is_empty() {
        build.push(Op::RemoveBlock { id: target })?;
    }
    if build.ops.is_empty() {
        return None;
    }
    let selection = caret.or_else(|| build.doc.contains(target).then(|| selection.clone()));
    Some(Transaction { ops: build.ops, selection, intent: Intent::Paste })
}

/// Puts copies of a fragment's blocks, with fresh IDs, under `parent`
/// from `base` on. A copy that would go past the depth limit goes in
/// at the deepest level allowed instead: after the blocks already
/// placed under its nearest copied ancestor that may still take
/// children, or after the other top-level copies. Returns the copies'
/// top-level IDs and a caret at the end of the last copy that has
/// text. With `relinked`, links between the blocks point at the copies.
pub(crate) fn place_copies(
    build: &mut Builder,
    fragment: &Document,
    parent: Option<BlockId>,
    base: usize,
    ids: &mut dyn IdSource,
    relinked: bool,
) -> Option<(Vec<BlockId>, Option<Selection>)> {
    let limit = build.doc.limits().depth;
    // Every ID first: a link may point at a block further on.
    let blocks = fragment.flat();
    let fresh: HashMap<BlockId, BlockId> = blocks.iter().map(|old| (*old, ids.next_id())).collect();
    let mut top = Vec::new();
    let mut caret = None;
    // The copies are worked out first and inserted together: each
    // copy's parent and depth, and how many children it has so far.
    let mut placed: HashMap<BlockId, (Option<BlockId>, usize, usize)> = HashMap::new();
    let outer = parent.map_or(0, |parent| build.doc.depth(parent));
    let mut ops = Vec::with_capacity(blocks.len());
    let mut olds = Vec::with_capacity(blocks.len());
    for old in blocks {
        let block = fragment.get(old)?;
        let id = *fresh.get(&old)?;
        let mut draft = BlockDraft::of_kind(id, block.kind.clone())
            // What must not exist twice is cleared by the type (B25).
            .props(build.doc.registry().duplicated(&block.kind, &block.props))
            .tunes(block.tunes.clone())
            .text(block.content.to_inline());
        // A table keeps its row and column IDs: they only need to be
        // unique inside it.
        draft.table = block.content.table().map(Table::to_draft);
        if relinked {
            crate::template::relink(&mut draft, &fresh);
        }
        // The copy of the nearest ancestor that may take a child
        // without passing the depth limit.
        let mut under = fragment.parent(old).and_then(|p| fresh.get(&p).copied());
        while let Some(at) = under.filter(|at| placed.get(at).is_some_and(|got| got.1 >= limit)) {
            let up = placed.get(&at).and_then(|got| got.0);
            under = up.filter(|up| Some(*up) != parent);
        }
        let op = match under.and_then(|under| Some((under, placed.get_mut(&under)?))) {
            Some((under, got)) => {
                let index = got.2;
                got.2 += 1;
                let depth = got.1 + 1;
                placed.insert(id, (Some(under), depth, 0));
                Op::InsertBlock { parent: Some(under), index, block: draft }
            }
            None => {
                let index = base + top.len();
                top.push(id);
                placed.insert(id, (parent, outer + 1, 0));
                Op::InsertBlock { parent, index, block: draft }
            }
        };
        ops.push(op);
        olds.push(old);
        if build.doc.registry().edits_text(block) {
            caret = Some(Selection::caret(id, block.content.len()));
        }
    }
    let mut from = 0;
    while let Err(at) = build.push_inserts(&ops[from..]) {
        // A copy the type's hook took past a limit goes in as it was.
        let Op::InsertBlock { parent, index, mut block } = ops[from + at].clone() else {
            return None;
        };
        block.props = fragment.get(olds[from + at])?.props.clone();
        build.push(Op::InsertBlock { parent, index, block })?;
        from += at + 1;
    }
    Some((top, caret))
}

/// Duplicates the blocks a command acts on, with what is nested in
/// them: the copies go after the last of them and come out selected.
pub fn duplicate_blocks(
    doc: &Document,
    selection: &Selection,
    ids: &mut dyn IdSource,
) -> Option<Transaction> {
    let blocks = targets(doc, selection);
    let last = *blocks.last()?;
    let fragment = copy_fragment(doc, &Selection::Blocks(blocks))?;
    let mut build = Builder::new(doc);
    let parent = doc.parent(last);
    let base = doc.index_in_parent(last)? + 1;
    let (top, _) = place_copies(&mut build, &fragment, parent, base, ids, false)?;
    Some(Transaction {
        ops: build.ops,
        selection: Some(Selection::Blocks(top)),
        intent: Intent::Command,
    })
}

/// Inserts a new block of `kind` at the caret, as a slash menu would:
/// an empty paragraph is converted in place, otherwise the block goes
/// after the current one. The caret lands in the new block when it
/// has text, or in a paragraph after it when it has none.
pub fn insert_block(
    doc: &Document,
    selection: &Selection,
    kind: &str,
    props: &Props,
    ids: &mut dyn IdSource,
) -> Option<Transaction> {
    let at = selection.head()?;
    let current = doc.get(at.block)?;
    let mut build = Builder::new(doc);
    let reuse = current.kind.is(kinds::PARAGRAPH)
        && current.content.is_empty()
        && current.children.is_empty();
    let id = if reuse {
        // The type first, so that its properties are checked against it.
        build.push(Op::SetKind { id: at.block, kind: BlockKind::new(kind) })?;
        for (key, value) in props {
            build.push(Op::SetProp {
                id: at.block,
                key: key.clone(),
                value: Some(value.clone()),
            })?;
        }
        at.block
    } else {
        let id = ids.next_id();
        let mut block = BlockDraft::new(id, kind);
        block.props = props.clone();
        let parent = doc.parent(at.block);
        let index = doc.index_in_parent(at.block)? + 1;
        build.push(Op::InsertBlock { parent, index, block })?;
        build.stamp(id)?;
        id
    };
    let caret = if content(&build.doc, id).is_some_and(Content::has_text) {
        id
    } else {
        build.paragraph_after(id, ids)?
    };
    Some(Transaction {
        ops: build.ops,
        selection: Some(Selection::caret(caret, 0)),
        intent: Intent::Command,
    })
}

/// What the selection holds, as a document of its own: the selected
/// blocks, with the first and last cut down to the selected text.
/// Blocks keep their nesting where their parent is selected too.
pub fn copy_fragment(doc: &Document, selection: &Selection) -> Option<Document> {
    if let Selection::CellText { .. } = selection {
        // Text in a cell copies as text, as in a paragraph.
        return crate::cell::copy_text(doc, selection);
    }
    let whole = |id: BlockId| 0..doc.get(id).map_or(0, |block| block.content.len());
    let ranges: Vec<(BlockId, std::ops::Range<usize>)> = match selection {
        Selection::Text { .. } => crate::build::block_ranges(doc, selection),
        // A selected block under another selected block comes along
        // with it, once.
        Selection::Blocks(_) => targets(doc, selection)
            .into_iter()
            .flat_map(|id| doc.subtree(id))
            .map(|id| (id, whole(id)))
            .collect(),
        // Selected cells copy as a table of their own (B41).
        Selection::Cells { .. } => return crate::cell_paste::copy_cells(doc, selection),
        _ => Vec::new(),
    };
    // A block of an unknown type that the selection crosses comes
    // whole: its text is not the editor's to cut.
    let ranges: Vec<_> = ranges
        .into_iter()
        .map(|(id, range)| if doc.edits_text(id) { (id, range) } else { (id, whole(id)) })
        .collect();
    if ranges.iter().all(|(_, range)| range.is_empty())
        && !matches!(selection, Selection::Blocks(_))
    {
        return None;
    }
    let mut out = Document::with_limits(doc.registry().clone(), doc.limits().clone());
    let whole_blocks = ranges.len() > 1 || matches!(selection, Selection::Blocks(_));
    for (id, range) in ranges {
        let block = doc.get(id)?;
        let text = block.content.to_inline();
        let whole = range.start == 0 && range.end == text.len();
        // Part of one block is just text; it does not carry the
        // block's type along.
        let plain = !whole_blocks && !whole;
        let mut draft = if plain {
            BlockDraft::new(id, kinds::PARAGRAPH)
        } else {
            BlockDraft::of_kind(id, block.kind.clone())
                .props(block.props.clone())
                .tunes(block.tunes.clone())
        };
        draft.text = text.slice(range);
        if !plain {
            draft.table = block.content.table().map(Table::to_draft);
        }
        let parent = doc.parent(id).filter(|parent| out.contains(*parent));
        let index = out.children(parent).len();
        out.apply(&Op::InsertBlock { parent, index, block: draft }).ok()?;
    }
    (!out.is_empty()).then_some(out)
}

/// A fragment held to the block types `offers` takes, for an editor
/// that offers only some (a compact preset). A block of any other type
/// that has text becomes a paragraph with its text, marks and
/// children; one with no text (a divider, a table of contents) is left
/// out, and its children take its place; a table becomes a paragraph
/// per row, its cells joined by tabs. Blocks of offered types are
/// kept as they are. IDs are kept; pasting gives fresh ones.
pub fn restrict_fragment(fragment: &Document, offers: &dyn Fn(&str) -> bool) -> Document {
    let mut out = Document::with_limits(fragment.registry().clone(), fragment.limits().clone());
    // IDs for the paragraphs a table turns into, past every ID in it.
    let mut next = fragment.flat().iter().map(|id| id.0).max().unwrap_or(0);
    for id in fragment.flat() {
        let Some(block) = fragment.get(id) else { continue };
        let keep = offers(block.kind.as_str());
        if let Some(table) = block.content.table().filter(|_| !keep) {
            // A table becomes a paragraph per row, its cells joined by
            // tabs (B37).
            let parent = fragment.parent(id).filter(|up| out.contains(*up));
            for line in crate::cell_paste::table_lines(table) {
                let Some(after) = next.checked_add(1) else { break };
                next = after;
                let draft = BlockDraft::new(BlockId(next), kinds::PARAGRAPH).text(line);
                let index = out.children(parent).len();
                let _ = out.apply(&Op::InsertBlock { parent, index, block: draft });
            }
            continue;
        }
        if !keep && !block.content.has_text() {
            continue;
        }
        let mut draft = BlockDraft::new(id, kinds::PARAGRAPH).text(block.content.to_inline());
        if keep {
            draft.kind = block.kind.clone();
            draft.props = block.props.clone();
        }
        draft.tunes = block.tunes.clone();
        // The nearest ancestor kept, which a left-out block's children
        // move up to; visiting in order keeps them in its place.
        let mut parent = fragment.parent(id);
        while let Some(up) = parent.filter(|up| !out.contains(*up)) {
            parent = fragment.parent(up);
        }
        let index = out.children(parent).len();
        // The fragment already met every limit, and this one has no
        // more blocks or depth than it; a refusal only leaves it out.
        let _ = out.apply(&Op::InsertBlock { parent, index, block: draft });
    }
    out
}
