// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use editor_model::{Affinity, BlockId, Document, Position, is_grapheme_boundary, prev_grapheme};
use loro::cursor::{Cursor, Side};

use crate::Store;

/// A position that survives edits, local and remote. Selection ends,
/// comment ranges and remote carets are held as anchors, never as raw
/// offsets.
///
/// An anchor also keeps its block's text and the block after it as
/// they were when it was taken, so that it can follow its text when a
/// split moves that text into new blocks.
#[derive(Clone, Debug)]
pub struct Anchor {
    pub(crate) block: BlockId,
    pub(crate) cursor: Option<Cursor>,
    pub(crate) affinity: Affinity,
    pub(crate) offset: usize,
    pub(crate) text: String,
    pub(crate) next: Option<BlockId>,
}

impl Anchor {
    pub fn block(&self) -> BlockId {
        self.block
    }
}

impl Store {
    /// An anchor at a position, or `None` when the block is gone, has
    /// no text, or the offset is not a grapheme boundary in it.
    pub fn anchor(&self, at: Position) -> Option<Anchor> {
        let block = self.snapshot.get(at.block)?;
        let text = block.content.text();
        if !is_grapheme_boundary(text, at.offset) {
            return None;
        }
        let chars = text.get(..at.offset)?.chars().count();
        let cursor = self.handles.get(&at.block)?.text.get_cursor(chars, Side::Middle);
        Some(Anchor {
            block: at.block,
            cursor,
            affinity: at.affinity,
            offset: at.offset,
            text: text.to_owned(),
            next: self.snapshot.next_in_order(at.block),
        })
    }

    /// Where an anchor points now. When the text after the anchor's
    /// block start was split off into new blocks, and the anchor was in
    /// that text, it follows the text into the block it is in now.
    ///
    /// The position is always on a grapheme boundary: when an edit
    /// joined the text around the anchor into one grapheme (a letter
    /// and an accent brought together by removing what was between
    /// them), it moves back to the start of that grapheme.
    pub fn resolve(&self, anchor: &Anchor) -> Option<Position> {
        let block = self.snapshot.get(anchor.block)?;
        let text = block.content.text();
        let chars = match &anchor.cursor {
            Some(cursor) => self.doc.get_cursor_pos(cursor).ok()?.current.pos,
            None => 0,
        };
        let offset = text.char_indices().nth(chars).map_or(text.len(), |(byte, _)| byte);
        let here = Position { block: anchor.block, offset, affinity: anchor.affinity };
        let at = split_off(&self.snapshot, anchor, here).unwrap_or(here);
        on_grapheme(&self.snapshot, at)
    }
}

/// The position, moved back to the start of its grapheme when it is
/// inside one.
fn on_grapheme(doc: &Document, mut at: Position) -> Option<Position> {
    let text = doc.get(at.block)?.content.text();
    if !is_grapheme_boundary(text, at.offset) {
        at.offset = prev_grapheme(text, at.offset);
    }
    Some(at)
}

/// Where the anchor is when its text was split off its block: the
/// blocks that now follow the anchor's block, up to the block that
/// followed it when the anchor was taken (which must still be there and
/// be reached), are new, their texts put
/// together are the tail its block lost, and the anchor was inside
/// that tail. `None` in every other case.
fn split_off(doc: &Document, anchor: &Anchor, here: Position) -> Option<Position> {
    let now = doc.get(anchor.block)?.content.text();
    let old = anchor.text.as_str();
    // The anchor's own text went: its cursor fell back to the end.
    if here.offset != now.len() {
        return None;
    }
    let mut parts = Vec::new();
    let mut tail_len = 0;
    let mut at = doc.next_in_order(anchor.block);
    while let Some(id) = at {
        if Some(id) == anchor.next || tail_len >= old.len() {
            break;
        }
        let text = doc.get(id)?.content.text();
        tail_len += text.len();
        parts.push((id, text));
        at = doc.next_in_order(id);
    }
    // The walk must end at the block that followed the anchor's block,
    // so every block it passed is new; when that block is gone or not
    // reached, the blocks passed may have been there before.
    if anchor.next.is_some() && at != anchor.next {
        return None;
    }
    let start = old.len().checked_sub(tail_len)?;
    let tail = old.get(start..)?;
    let joined: String = parts.iter().map(|(_, text)| *text).collect();
    if parts.is_empty() || tail != joined || anchor.offset <= start {
        return None;
    }
    // The tail is still at the end of the block: nothing was split off.
    if now.len() >= old.len() && now.ends_with(tail) {
        return None;
    }
    let mut offset = anchor.offset - start;
    for (id, text) in parts {
        if offset <= text.len() {
            return Some(Position { block: id, offset, affinity: anchor.affinity });
        }
        offset -= text.len();
    }
    None
}
