// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The byte form of an anchor, so that a caret or a selection end can
//! travel to another replica and be resolved there.
//!
//! Version 1, all integers little-endian:
//!
//! | Bytes | Field |
//! |---|---|
//! | 1 | version, `1` |
//! | 16 | block ID |
//! | 1 | affinity: `0` before, `1` after |
//! | 8 | offset in UTF-8 bytes when the anchor was taken |
//! | 4 | length `n` of the position marker, `0` when there is none |
//! | n | the replicated text's position marker |
//!
//! Nothing may follow. The block's text is not sent: the receiving
//! store takes it, and the block after it, from its own document.

use editor_model::{Affinity, BlockId, is_grapheme_boundary, prev_grapheme};
use loro::ContainerTrait;
use loro::cursor::Cursor;

use crate::{Anchor, Store};

const VERSION: u8 = 1;
/// No position marker is near this; a longer one is damaged.
const MAX_MARKER: usize = 4096;

impl Anchor {
    /// The anchor as bytes another replica can decode with
    /// [`Store::decode_anchor`].
    pub fn encode(&self) -> Vec<u8> {
        let marker = self.cursor.as_ref().map(Cursor::encode).unwrap_or_default();
        let mut out = Vec::with_capacity(30 + marker.len());
        out.push(VERSION);
        out.extend_from_slice(&self.block.0.to_le_bytes());
        out.push(match self.affinity {
            Affinity::Before => 0,
            // After, and any later affinity, which reads back as After.
            _ => 1,
        });
        out.extend_from_slice(&(self.offset as u64).to_le_bytes());
        out.extend_from_slice(&(marker.len() as u32).to_le_bytes());
        out.extend_from_slice(&marker);
        out
    }
}

impl Store {
    /// Reads an anchor another replica encoded with [`Anchor::encode`].
    /// It points where its position marker is in this store's text of
    /// the block, and follows its text from there on as an anchor
    /// taken here does. `None` when the bytes are damaged or of an
    /// unknown version, the block is not here or has no text, or the
    /// marker is not in that block's text. A marker that falls inside a
    /// grapheme here, because edits joined the text around it, is moved
    /// back to the start of that grapheme. Without a marker the sent
    /// offset must be a grapheme boundary of the text here.
    /// A marker for text this replica has not received yet also gives
    /// `None`; decode it again after the next merge. A split made here
    /// before the anchor is decoded is not followed: the anchor lands at
    /// the end of the first block.
    pub fn decode_anchor(&self, bytes: &[u8]) -> Option<Anchor> {
        let mut read = Reader(bytes);
        if read.take(1)? != [VERSION] {
            return None;
        }
        let block = BlockId(u128::from_le_bytes(read.take(16)?.try_into().ok()?));
        let affinity = match read.take(1)? {
            [0] => Affinity::Before,
            [1] => Affinity::After,
            _ => return None,
        };
        let sent = u64::from_le_bytes(read.take(8)?.try_into().ok()?);
        let len = u32::from_le_bytes(read.take(4)?.try_into().ok()?) as usize;
        if len > MAX_MARKER {
            return None;
        }
        let marker = read.take(len)?;
        if !read.0.is_empty() {
            return None;
        }
        let text = self.snapshot.get(block)?.content.text();
        let handles = self.handles.get(&block)?;
        let (cursor, offset) = if marker.is_empty() {
            let offset = usize::try_from(sent).ok()?;
            if !is_grapheme_boundary(text, offset) {
                return None;
            }
            (None, offset)
        } else {
            let cursor = Cursor::decode(marker).ok()?;
            if cursor.container != handles.text.id() {
                return None;
            }
            let chars = self.doc.get_cursor_pos(&cursor).ok()?.current.pos;
            let mut offset = text.char_indices().nth(chars).map_or(text.len(), |(byte, _)| byte);
            if !is_grapheme_boundary(text, offset) {
                offset = prev_grapheme(text, offset);
            }
            (Some(cursor), offset)
        };
        Some(Anchor {
            block,
            cursor,
            affinity,
            offset,
            text: text.to_owned(),
            next: self.snapshot.next_in_order(block),
        })
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = (self.0.get(..n)?, self.0.get(n..)?);
        self.0 = rest;
        Some(head)
    }
}
