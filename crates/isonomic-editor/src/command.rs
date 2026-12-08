// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use editor_model::{BlockId, MarkKind};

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
    Undo,
    Redo,
    SelectAll,
}
