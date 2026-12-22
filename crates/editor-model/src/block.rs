// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{BlockId, InlineText, Props, Table, TableDraft};

/// Names of the standard block types.
pub mod kinds {
    pub const PARAGRAPH: &str = "paragraph";
    pub const HEADING: &str = "heading";
    pub const BULLETED: &str = "bulleted_list";
    pub const NUMBERED: &str = "numbered_list";
    pub const TODO: &str = "todo";
    pub const QUOTE: &str = "quote";
    pub const DIVIDER: &str = "divider";
    pub const CODE: &str = "code";
    pub const CALLOUT: &str = "callout";
    pub const TOGGLE: &str = "toggle";
    pub const TABLE_OF_CONTENTS: &str = "table_of_contents";
    pub const IMAGE: &str = "image";
    pub const FILE: &str = "file";
    pub const BOOKMARK: &str = "bookmark";
    pub const TABLE: &str = "table";
    /// An equation on its own lines: its text is the TeX source.
    pub const EQUATION: &str = "equation";
    /// Something another engine holds, shown in place ([`crate::embed`]).
    pub const EMBED: &str = "embed";
    /// Something to press ([`crate::button`]).
    pub const BUTTON: &str = "button";
    /// A shared document, shown in place ([`crate::synced`]).
    pub const SYNCED: &str = "synced";
    /// Columns side by side: holds `column` blocks only.
    pub const COLUMN_LIST: &str = "column_list";
    /// One column of a column list: holds any blocks.
    pub const COLUMN: &str = "column";
}

/// A block type's name, such as `paragraph` or `acme.kanban`.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BlockKind(Arc<str>);

impl BlockKind {
    pub fn new(name: &str) -> Self {
        Self(Arc::from(name))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is(&self, name: &str) -> bool {
        &*self.0 == name
    }
}

impl fmt::Debug for BlockKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "BlockKind({})", self.0)
    }
}

impl fmt::Display for BlockKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Serialize for BlockKind {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for BlockKind {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Self::new(&String::deserialize(d)?))
    }
}

/// A block's own content: its text, or a table's rows, columns and
/// cells.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Content {
    Inline(InlineText),
    Plain(String),
    None,
    /// A table. It has no text of its own: [`Content::text`] is empty
    /// and [`Content::has_text`] is false, so code that knows nothing
    /// of tables treats one as a block without text.
    Table(Arc<Table>),
}

impl Content {
    /// The text as a plain string; empty when the block has none.
    pub fn text(&self) -> &str {
        match self {
            Self::Inline(inline) => inline.text(),
            Self::Plain(text) => text,
            Self::None | Self::Table(_) => "",
        }
    }

    pub fn len(&self) -> usize {
        self.text().len()
    }

    pub fn is_empty(&self) -> bool {
        self.text().is_empty()
    }

    pub fn has_text(&self) -> bool {
        matches!(self, Self::Inline(_) | Self::Plain(_))
    }

    /// The table, for a table block.
    pub fn table(&self) -> Option<&Table> {
        match self {
            Self::Table(table) => Some(table),
            _ => None,
        }
    }

    /// How many runs the text has as rich text, without copying it.
    pub(crate) fn run_count(&self) -> usize {
        match self {
            Self::Inline(inline) => inline.runs().len(),
            Self::Plain(text) => usize::from(!text.is_empty()),
            Self::None | Self::Table(_) => 0,
        }
    }

    /// How many of those runs overlap a byte range.
    pub(crate) fn runs_over(&self, range: std::ops::Range<usize>) -> usize {
        match self {
            Self::Inline(inline) => inline.runs_over(range),
            Self::Plain(_) => usize::from(range.start < range.end),
            Self::None | Self::Table(_) => 0,
        }
    }

    /// The text as rich text; plain text comes back unmarked.
    pub fn to_inline(&self) -> InlineText {
        match self {
            Self::Inline(inline) => inline.clone(),
            Self::Plain(text) => InlineText::plain(text),
            Self::None | Self::Table(_) => InlineText::new(),
        }
    }
}

/// One block of a document snapshot.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Block {
    pub id: BlockId,
    pub kind: BlockKind,
    pub props: Props,
    pub tunes: Props,
    pub content: Content,
    pub children: Vec<BlockId>,
}

/// A block to insert. Its text is always given as rich text; the
/// block type decides how it is kept. A table block is given its
/// rows, columns and cells in `table`; a block of any other type takes
/// none.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockDraft {
    pub id: BlockId,
    pub kind: BlockKind,
    pub props: Props,
    pub tunes: Props,
    pub text: InlineText,
    pub table: Option<TableDraft>,
}

impl BlockDraft {
    pub fn new(id: BlockId, kind: &str) -> Self {
        Self::of_kind(id, BlockKind::new(kind))
    }

    /// As [`BlockDraft::new`], with the type's name already made.
    pub fn of_kind(id: BlockId, kind: BlockKind) -> Self {
        Self {
            id,
            kind,
            props: Props::new(),
            tunes: Props::new(),
            text: InlineText::new(),
            table: None,
        }
    }

    /// The rows, columns and cells of a table block.
    pub fn table(mut self, table: TableDraft) -> Self {
        self.table = Some(table);
        self
    }

    pub fn props(mut self, props: Props) -> Self {
        self.props = props;
        self
    }

    pub fn tunes(mut self, tunes: Props) -> Self {
        self.tunes = tunes;
        self
    }

    pub fn text(mut self, text: InlineText) -> Self {
        self.text = text;
        self
    }

    pub fn prop(mut self, key: &str, value: impl Into<crate::PropValue>) -> Self {
        self.props.insert(key.to_owned(), value.into());
        self
    }
}
