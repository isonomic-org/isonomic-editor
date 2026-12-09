// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::ops::Range;

use editor_model::{
    ATOM_CHAR, BlockId, Document, InlineText, Intent, MarkKind, Op, Transaction,
    is_grapheme_boundary,
};

/// A mark [`Command::ToggleMark`] sets or clears on the selection, or
/// on the next characters typed at a caret.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Mark {
    Bold,
    Italic,
    Underline,
    Strike,
    Code,
    /// In the default highlight color.
    Highlight,
}

impl Mark {
    pub(crate) fn kind(self) -> MarkKind {
        match self {
            Mark::Bold => MarkKind::Bold,
            Mark::Italic => MarkKind::Italic,
            Mark::Underline => MarkKind::Underline,
            Mark::Strike => MarkKind::Strike,
            Mark::Code => MarkKind::Code,
            Mark::Highlight => MarkKind::Highlight,
        }
    }
}

/// What an app can ask an editor to do, as a person at the keyboard
/// would. Each edit is one undo step; in a read-only editor edits,
/// undo and redo do nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Command {
    /// Types text at the selection, replacing what is selected. Input
    /// rules fire as they do for typing.
    InsertText(String),
    /// Splits the block at the caret.
    Newline,
    /// Deletes back one character, or what is selected.
    Backspace,
    /// Deletes forward one character, or what is selected.
    Delete,
    Indent,
    Outdent,
    ToggleMark(Mark),
    /// Checks or unchecks a to-do.
    ToggleTodo(BlockId),
    /// Replaces `range` of a block's text, in UTF-8 bytes, with plain
    /// `with`, as an app filling in text would; an empty range inserts.
    /// The selection stays on the text it was on: text put in before
    /// the caret, or right at it, moves it on. Nothing happens when the
    /// block holds no text (or is of a type the editor does not know),
    /// or an end of the range is past the text or inside a character.
    ReplaceText {
        block: BlockId,
        range: Range<usize>,
        with: String,
    },
    Undo,
    Redo,
    SelectAll,
}

/// The transaction [`Command::ReplaceText`] applies, or `None` when it
/// would do nothing.
pub(crate) fn replace_text(
    doc: &Document,
    block: BlockId,
    range: Range<usize>,
    with: &str,
) -> Option<Transaction> {
    let text = doc.get(block).filter(|b| doc.registry().edits_text(b))?.content.text();
    let fits = range.start <= range.end
        && is_grapheme_boundary(text, range.start)
        && is_grapheme_boundary(text, range.end);
    // Atoms are not text an app can type; plain text keeps none.
    let with: String = with.chars().filter(|ch| *ch != ATOM_CHAR).collect();
    if !fits || (range.is_empty() && with.is_empty()) {
        return None;
    }
    let op = Op::ReplaceText { id: block, range, with: InlineText::plain(&with) };
    Some(Transaction::new(Intent::Command).op(op))
}
