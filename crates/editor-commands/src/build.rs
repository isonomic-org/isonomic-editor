// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared helpers: selection geometry and a sequential op builder.

use std::collections::HashSet;
use std::ops::Range;

use editor_model::{
    BlockDraft, BlockId, Content, Document, IdSource, InlineText, Op, Position, PropValue, Props,
    Selection, VERSION_KEY, is_grapheme_boundary, kinds, names, next_grapheme, prev_grapheme,
};

/// Builds a list of operations against a scratch copy of the
/// document, so each operation sees the effect of the ones before it.
pub struct Builder {
    pub doc: Document,
    pub ops: Vec<Op>,
}

impl Builder {
    pub fn new(doc: &Document) -> Self {
        Self { doc: doc.clone(), ops: Vec::new() }
    }

    pub fn push(&mut self, op: Op) -> Option<()> {
        self.doc.apply(&op).ok()?;
        let retyped = match &op {
            Op::SetKind { id, .. } => Some(*id),
            _ => None,
        };
        self.ops.push(op);
        // A block given a type here is written under its version.
        match retyped {
            Some(id) => self.stamp(id),
            None => Some(()),
        }
    }

    /// Pushes `ops`, blocks inserted one after another, as `push` would
    /// one at a time, but in time in proportion to how many there are
    /// when they go into a long list. Stops at the first one refused
    /// and gives its place in `ops`; the ones before it stay pushed.
    pub fn push_inserts(&mut self, ops: &[Op]) -> Result<(), usize> {
        debug_assert!(ops.iter().all(|op| matches!(op, Op::InsertBlock { .. })));
        let done = self.doc.apply_all(ops).map_err(|(at, _)| at);
        let pushed = done.err().unwrap_or(ops.len());
        self.ops.extend_from_slice(&ops[..pushed]);
        done
    }

    /// Records in a block made or retyped here the version its type is
    /// registered at (B28): `$version` for a type past version 1, none
    /// otherwise. A pasted block keeps the version it carries.
    pub fn stamp(&mut self, id: BlockId) -> Option<()> {
        let block = self.doc.get(id)?;
        let version = self.doc.registry().get(&block.kind).map_or(1, |schema| schema.version);
        let stored = block.props.get(VERSION_KEY).cloned();
        let wanted = (version > 1).then(|| PropValue::Int(i64::from(version)));
        if stored == wanted {
            return Some(());
        }
        self.push(Op::SetProp { id, key: VERSION_KEY.to_owned(), value: wanted })
    }

    /// Moves `id` to sit right after `after`, as its sibling.
    pub fn move_after(&mut self, id: BlockId, after: BlockId) -> Option<()> {
        let parent = self.doc.parent(after);
        let mut index = self.doc.index_in_parent(after)? + 1;
        if self.doc.parent(id) == parent && self.doc.index_in_parent(id)? < index {
            index -= 1;
        }
        self.push(Op::MoveBlock { id, parent, index })
    }

    /// Lifts the children of `id` out, in order, to follow it.
    pub fn lift_children(&mut self, id: BlockId) -> Option<()> {
        let children = self.doc.children(Some(id)).to_vec();
        for child in children.into_iter().rev() {
            self.move_after(child, id)?;
        }
        Some(())
    }

    /// Inserts an empty paragraph after `after` and returns its ID.
    pub fn paragraph_after(&mut self, after: BlockId, ids: &mut dyn IdSource) -> Option<BlockId> {
        let id = ids.next_id();
        let parent = self.doc.parent(after);
        let index = self.doc.index_in_parent(after)? + 1;
        self.push(Op::InsertBlock { parent, index, block: BlockDraft::new(id, kinds::PARAGRAPH) })?;
        Some(id)
    }
}

/// A block's content as commands see it: no text for a block of a
/// type the document does not know, so no text command reaches into it.
pub fn content(doc: &Document, id: BlockId) -> Option<&Content> {
    doc.editable(id)
}

/// An operation that replaces `range` of a block's text with `with`,
/// where either end of the range may fall inside a grapheme (an input
/// method can name such a range). The range is widened to the
/// graphemes it touches, and the parts of them outside the range are
/// put back around `with` with their marks and atoms, so the
/// operation's ends are grapheme boundaries and the text comes out as
/// if `range` alone had been replaced. `None` when the block has no
/// text or the range is not in it on character boundaries.
pub fn replace_op(
    doc: &Document,
    id: BlockId,
    range: Range<usize>,
    with: InlineText,
) -> Option<Op> {
    let content = content(doc, id).filter(|content| content.has_text())?;
    let text = content.text();
    let fits = range.start <= range.end
        && range.end <= text.len()
        && text.is_char_boundary(range.start)
        && text.is_char_boundary(range.end);
    if !fits {
        return None;
    }
    let start = floor_grapheme(text, range.start);
    let end = ceil_grapheme(text, range.end);
    if (start, end) == (range.start, range.end) {
        return Some(Op::ReplaceText { id, range, with });
    }
    let old = content.to_inline();
    let mut joined = old.slice(start..range.start);
    joined.append(&with);
    joined.append(&old.slice(range.end..end));
    Some(Op::ReplaceText { id, range: start..end, with: joined })
}

/// The grapheme boundary at or before `offset`.
pub fn floor_grapheme(text: &str, offset: usize) -> usize {
    if is_grapheme_boundary(text, offset) { offset } else { prev_grapheme(text, offset) }
}

/// The grapheme boundary at or after `offset`.
pub fn ceil_grapheme(text: &str, offset: usize) -> usize {
    if is_grapheme_boundary(text, offset) { offset } else { next_grapheme(text, offset) }
}

/// Whether a position names existing text on a character boundary.
pub fn valid(doc: &Document, at: Position) -> bool {
    content(doc, at.block)
        .is_some_and(|content| content.has_text() && content.text().is_char_boundary(at.offset))
}

/// A text selection's ends in document order.
pub fn ordered(doc: &Document, selection: &Selection) -> Option<(Position, Position)> {
    let Selection::Text { anchor, head } = selection else {
        return None;
    };
    if !valid(doc, *anchor) || !valid(doc, *head) {
        return None;
    }
    let forward = if anchor.block == head.block {
        anchor.offset <= head.offset
    } else {
        doc.path(anchor.block)? <= doc.path(head.block)?
    };
    Some(if forward { (*anchor, *head) } else { (*head, *anchor) })
}

/// The text ranges a selection covers, block by block.
pub fn block_ranges(doc: &Document, selection: &Selection) -> Vec<(BlockId, Range<usize>)> {
    let Some((start, end)) = ordered(doc, selection) else {
        return Vec::new();
    };
    if start.block == end.block {
        return vec![(start.block, start.offset..end.offset)];
    }
    let mut out = Vec::new();
    let mut at = Some(start.block);
    while let Some(id) = at {
        let len = content(doc, id).map_or(0, Content::len);
        let range = match id {
            id if id == start.block => start.offset..len,
            id if id == end.block => 0..end.offset,
            _ => 0..len,
        };
        out.push((id, range));
        if id == end.block {
            break;
        }
        at = doc.next_in_order(id);
    }
    out
}

/// Up to this many blocks, `targets` orders them by their paths;
/// past it, by one walk of the document, so a large selection costs
/// the document's size rather than the selection's times its siblings.
const SORT_BY_PATH: usize = 16;

/// The blocks a command acts on: the selected blocks, minus any whose
/// ancestor is also selected, in document order. A selection inside a
/// table names no block: the commands that act on blocks (turn into,
/// indent, move, tunes) do not reach through a cell to its table, which
/// Escape selects as a block.
pub fn targets(doc: &Document, selection: &Selection) -> Vec<BlockId> {
    let all: Vec<BlockId> = match selection {
        Selection::Blocks(ids) => ids.iter().copied().filter(|id| doc.contains(*id)).collect(),
        Selection::Text { .. } => {
            block_ranges(doc, selection).into_iter().map(|(id, _)| id).collect()
        }
        Selection::CellText { .. } | Selection::Cells { .. } => Vec::new(),
        _ => Vec::new(),
    };
    let chosen: HashSet<BlockId> = all.iter().copied().collect();
    let under_chosen = |id: BlockId| {
        let mut at = doc.parent(id);
        // A well-formed tree has no cycle; the bound keeps a bad one finite.
        for _ in 0..=doc.len() {
            match at {
                Some(parent) if chosen.contains(&parent) => return true,
                Some(parent) => at = doc.parent(parent),
                None => return false,
            }
        }
        false
    };
    let kept: HashSet<BlockId> = chosen.iter().copied().filter(|id| !under_chosen(*id)).collect();
    if kept.len() <= SORT_BY_PATH {
        let mut out: Vec<BlockId> = kept.into_iter().collect();
        out.sort_by_cached_key(|id| doc.path(*id));
        return out;
    }
    doc.flat().into_iter().filter(|id| kept.contains(id)).collect()
}

/// Deletes the text between two ordered positions, joining the last
/// block's remaining text onto the first.
pub fn delete_range(build: &mut Builder, start: Position, end: Position) -> Option<()> {
    if start.block == end.block {
        if start.offset == end.offset {
            return Some(());
        }
        let op = replace_op(&build.doc, start.block, start.offset..end.offset, InlineText::new())?;
        return build.push(op);
    }
    let flat = build.doc.flat();
    let first = flat.iter().position(|id| *id == start.block)?;
    let last = flat.iter().position(|id| *id == end.block)?;
    let doomed = flat.get(first + 1..=last)?.to_vec();
    let tail = content(&build.doc, end.block)?.to_inline();
    let tail = tail.slice(end.offset..tail.len());
    let len = content(&build.doc, start.block)?.len();
    build.push(replace_op(&build.doc, start.block, start.offset..len, tail)?)?;
    // Blocks under a removed block that lie past the selection survive:
    // they move out to follow the topmost removed ancestor.
    for id in doomed.iter().rev() {
        let survivors: Vec<BlockId> = build
            .doc
            .children(Some(*id))
            .iter()
            .copied()
            .filter(|child| !doomed.contains(child))
            .collect();
        let mut top = *id;
        while let Some(parent) = build.doc.parent(top).filter(|parent| doomed.contains(parent)) {
            top = parent;
        }
        for child in survivors.into_iter().rev() {
            build.move_after(child, top)?;
        }
    }
    for id in doomed {
        if build.doc.contains(id) {
            build.push(Op::RemoveBlock { id })?;
        }
    }
    Some(())
}

/// Gives a block whose type changes exactly the properties `props`: an
/// old property not among them is cleared, as none carries over to
/// another type. Converting a block and input rules both go through
/// here, so a property that should survive a type change is kept in
/// one place only.
pub(crate) fn retype_props(build: &mut Builder, id: BlockId, props: &Props) -> Option<()> {
    let old = build.doc.get(id)?.props.clone();
    // The editor's own keys, such as `$version`, are not the type's.
    let gone = |key: &&String| !props.contains_key(*key) && !names::is_reserved_key(key);
    for key in old.keys().filter(gone) {
        build.push(Op::SetProp { id, key: key.clone(), value: None })?;
    }
    for (key, value) in props {
        if old.get(key) != Some(value) {
            build.push(Op::SetProp { id, key: key.clone(), value: Some(value.clone()) })?;
        }
    }
    Some(())
}

/// `offset`, or the end of the grapheme it falls inside: text put in
/// before a caret can join with the text after it into one grapheme,
/// and the caret then goes past all of it.
pub(crate) fn past_grapheme(text: &str, offset: usize) -> usize {
    match editor_model::is_grapheme_boundary(text, offset) {
        true => offset,
        false => editor_model::next_grapheme(text, offset),
    }
}

/// Where the caret goes once text was put in at `at` in `id`, whose
/// text was `old_len` bytes long before: past what was put in, on a
/// grapheme boundary.
pub(crate) fn caret_after_insert(doc: &Document, id: BlockId, at: usize, old_len: usize) -> usize {
    let text = content(doc, id).map_or("", Content::text);
    past_grapheme(text, (at + text.len()).saturating_sub(old_len))
}
