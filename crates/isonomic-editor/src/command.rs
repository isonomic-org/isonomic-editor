// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::ops::Range;

use editor_model::{
    ATOM_CHAR, BlockId, Document, Embed, InlineText, Intent, MarkKind, Op, Transaction,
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
    /// Puts copies of a fragment's blocks in at the selection, as one
    /// undo step: in place of an empty paragraph, otherwise after the
    /// block (B51). The bytes are what [`crate::Editor::fragment`] gave;
    /// nothing happens when they are not a fragment. The copies have IDs
    /// of their own, and links between the blocks point at the copies.
    InsertFragment(Vec<u8>),
    Undo,
    Redo,
    SelectAll,
    /// Pastes HTML from elsewhere at the selection, as a paste would:
    /// read through the allow-list, so the structure and marks the
    /// model has are kept and everything else is left out with its text
    /// kept; cell by cell over selected cells, and as written in a code
    /// block. HTML past the paste limit, or holding nothing, does
    /// nothing.
    PasteHtml(String),
    /// Puts an embed in at the selection: in place of an empty
    /// paragraph, otherwise after the block or the last selected one.
    /// Nothing happens in a compact editor, or when [`Embed::fits`]
    /// says no; a title or fallback past its limit is cut.
    InsertEmbed(Embed),
    /// Puts a button in at the selection, as `InsertEmbed` puts an embed
    /// (B52): pressed, it runs `action` with `args`. Nothing happens
    /// when the action's name is not one, or the arguments are past the
    /// limits; a label past its limit is cut.
    InsertButton {
        label: String,
        action: String,
        args: CommandArgs,
    },
    /// Moves the blocks the selection touches into a new shared document
    /// and puts a synced block in their place (B53), as one undo step.
    /// The host is asked for the shared document first
    /// (`Host::shared_create`), so this changes nothing yet and
    /// [`crate::Editor::run`] gives `false`; `Change::Edited` and
    /// `Change::SharedEdited` follow. Nothing happens when the host keeps
    /// none, or one of the blocks is or holds a synced block.
    TurnIntoSynced,
    /// Puts a synced block that shows the shared document of this ID in
    /// at the selection, as `InsertEmbed` puts an embed.
    InsertSynced(String),
    /// Puts copies of what this synced block shows in its place, as the
    /// page's own blocks.
    Unsync(BlockId),
    /// Runs an app's command (`extend::BlockCommand`) by name, on the
    /// selection. Nothing happens when the editor is read-only, no
    /// command has the name, the arguments are past the limits, the
    /// command's `is_enabled` says no, or it makes no edit or panics.
    Custom {
        name: String,
        args: CommandArgs,
    },
}

impl Command {
    /// Whether it says which block it is for, rather than being for the
    /// selection.
    pub(crate) fn names_a_block(&self) -> bool {
        matches!(self, Self::ToggleTodo(_) | Self::ReplaceText { .. } | Self::Unsync(_))
    }
}

/// A command's arguments: one plain value, held as its canonical JSON
/// text so that [`Command`] compares as bytes. Arguments past the
/// limits (64 KiB, nested 64 levels) are held as none, and a command
/// given them does not run.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CommandArgs(Option<String>);

impl CommandArgs {
    pub fn new(value: impl Into<editor_model::PropValue>) -> Self {
        let value = value.into();
        Self(
            editor_commands::args_fit(&value)
                .then(|| editor_formats::value_to_json(&value))
                .flatten(),
        )
    }

    /// The value, or `None` for arguments past the limits.
    pub fn value(&self) -> Option<editor_model::PropValue> {
        self.0.as_deref().and_then(editor_formats::value_from_json)
    }

    /// The canonical JSON text, or `None` for arguments past the limits.
    pub fn as_json(&self) -> Option<&str> {
        self.0.as_deref()
    }
}

impl Default for CommandArgs {
    /// No arguments: null.
    fn default() -> Self {
        Self::new(editor_model::PropValue::Null)
    }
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
