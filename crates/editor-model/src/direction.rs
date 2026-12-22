// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which way a block reads. A direction is worked out from the text and
//! never stored, so opening a document writes nothing.

use unicode_bidi::{BidiClass, bidi_class, get_base_direction_full};

use crate::{BlockId, Content, Document};

/// The way text reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Direction {
    #[default]
    Ltr,
    Rtl,
}

impl Direction {
    pub fn is_rtl(self) -> bool {
        self == Self::Rtl
    }
}

/// How many blocks before one that says nothing of its own direction are
/// asked for theirs.
const MOST_ASKED: usize = 64;

/// The direction of the first character of `text` that has a strong one
/// (rules P2 and P3 of the Unicode bidirectional algorithm). `None` when
/// there is none: empty text, digits, punctuation, emoji, inline atoms.
pub fn base_direction(text: &str) -> Option<Direction> {
    match get_base_direction_full(text) {
        unicode_bidi::Direction::Ltr => Some(Direction::Ltr),
        unicode_bidi::Direction::Rtl => Some(Direction::Rtl),
        unicode_bidi::Direction::Mixed => None,
    }
}

/// Whether any of `text` may be drawn right to left.
pub fn has_rtl(text: &str) -> bool {
    use BidiClass::{AL, AN, R, RLE, RLI, RLO};
    !text.is_ascii() && text.chars().any(|c| matches!(bidi_class(c), R | AL | AN | RLE | RLI | RLO))
}

/// The direction a block of formatted text reads in: its own text's, else
/// that of the nearest block before it, among its siblings and then the
/// blocks it is in, whose text has one. `None` when none has, and for a
/// block without formatted text; code always reads left to right.
pub fn block_direction(doc: &Document, id: BlockId) -> Option<Direction> {
    let own = |id: BlockId| match &doc.get(id)?.content {
        Content::Inline(text) => Some(base_direction(text.text())),
        _ => None,
    };
    if let Some(direction) = own(id)? {
        return Some(direction);
    }
    let mut parent = doc.parent(id);
    let mut before = doc.index_in_parent(id)?;
    for _ in 0..MOST_ASKED {
        let at = match before.checked_sub(1) {
            Some(place) => {
                before = place;
                *doc.children(parent).get(place)?
            }
            None => {
                let up = parent?;
                parent = doc.parent(up);
                before = doc.index_in_parent(up)?;
                up
            }
        };
        if let Some(Some(direction)) = own(at) {
            return Some(direction);
        }
    }
    None
}
