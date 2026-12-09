// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading rich text: a block's or a table cell's text, stretch by
//! stretch with its marks, and the inline atoms in it (mentions and
//! the like) with their attributes. Read-only views over the document
//! a snapshot holds; nothing here copies the text.

use std::ops::Range;

use editor_model::{
    Atom, Block, CellKey, Content, InlineText, MarkKind, Marks, PropValue, Run, Table,
};

/// A block's or a cell's rich text, to read. Offsets are UTF-8 bytes
/// of [`RichText::text`]. Every edge the editor makes falls on a
/// grapheme boundary; text that came from elsewhere can put a mark's
/// edge inside a grapheme, and then it is still a character boundary.
#[derive(Clone, Copy, Debug)]
pub struct RichText<'a> {
    inline: &'a InlineText,
}

impl<'a> RichText<'a> {
    /// The rich text `inline` holds, as `Content::Inline` and
    /// `Table::cell` give it.
    pub fn new(inline: &'a InlineText) -> Self {
        Self { inline }
    }

    /// A block's rich text; `None` for a block whose content is not
    /// rich text (a code block's plain text, a divider, a table).
    pub fn of_block(block: &'a Block) -> Option<Self> {
        match &block.content {
            Content::Inline(inline) => Some(Self::new(inline)),
            _ => None,
        }
    }

    /// A table cell's rich text; `None` for an empty cell, or one that
    /// is not in the table.
    pub fn of_cell(table: &'a Table, cell: CellKey) -> Option<Self> {
        table.cell(cell).map(Self::new)
    }

    /// All of the text. An atom is one U+FFFC character in it.
    pub fn text(&self) -> &'a str {
        self.inline.text()
    }

    /// The text's length in bytes.
    pub fn len(&self) -> usize {
        self.inline.len()
    }

    pub fn is_empty(&self) -> bool {
        self.inline.is_empty()
    }

    /// The text in order, in stretches that each have one set of marks.
    /// An atom is a stretch of its own. Two stretches next to each other
    /// differ in their marks, unless one of them is an atom; empty text
    /// has none.
    pub fn spans(&self) -> impl Iterator<Item = Span<'a>> + use<'a> {
        let text = self.inline.text();
        self.inline.spans().map(move |(range, run)| Span { text: &text[range.clone()], range, run })
    }

    /// The inline atoms, in order.
    pub fn atoms(&self) -> impl Iterator<Item = InlineAtom<'a>> + use<'a> {
        self.spans().filter_map(|span| span.atom())
    }

    /// Where mark `kind` holds, in the longest ranges with one value:
    /// stretches next to each other that both have it with the same
    /// value, as when bold and italic overlap, make one range. The value
    /// is a link's address or a color's name, `None` for a mark without
    /// one.
    pub fn ranges(
        &self,
        kind: MarkKind,
    ) -> impl Iterator<Item = (Range<usize>, Option<&'a str>)> + use<'a> {
        let mut spans = self.spans().filter(move |span| span.has(kind)).peekable();
        std::iter::from_fn(move || {
            let first = spans.next()?;
            let value = first.value(kind);
            let mut range = first.range();
            while let Some(next) = spans.peek() {
                if next.range().start != range.end || next.value(kind) != value {
                    break;
                }
                range.end = next.range().end;
                spans.next();
            }
            Some((range, value))
        })
    }
}

/// A stretch of rich text with one set of marks, or one inline atom.
#[derive(Clone, Debug)]
pub struct Span<'a> {
    range: Range<usize>,
    text: &'a str,
    run: &'a Run,
}

impl<'a> Span<'a> {
    /// Where the stretch is, in bytes of the whole text.
    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }

    /// The stretch's text; U+FFFC for an atom.
    pub fn text(&self) -> &'a str {
        self.text
    }

    /// Whether the stretch has mark `kind`.
    pub fn has(&self, kind: MarkKind) -> bool {
        self.run.marks.has(kind)
    }

    /// The value of a mark that carries one: a link's address, a
    /// highlight's or a color's name. `None` when the stretch does not
    /// have the mark, or the mark carries no value.
    pub fn value(&self, kind: MarkKind) -> Option<&'a str> {
        value(&self.run.marks, kind)
    }

    /// The marks the stretch has, in the order of [`MarkKind::ALL`].
    pub fn marks(&self) -> impl Iterator<Item = MarkKind> + use<'a> {
        let marks = &self.run.marks;
        MarkKind::ALL.into_iter().filter(move |kind| marks.has(*kind))
    }

    /// Whether the stretch has no marks.
    pub fn is_plain(&self) -> bool {
        self.run.marks.is_plain()
    }

    /// The atom, when the stretch is one.
    pub fn atom(&self) -> Option<InlineAtom<'a>> {
        let atom = self.run.atom.as_ref()?;
        Some(InlineAtom { at: self.range.start, len: self.range.len(), atom })
    }
}

fn value(marks: &Marks, kind: MarkKind) -> Option<&str> {
    match kind {
        MarkKind::Link => marks.link.as_deref(),
        MarkKind::Highlight => marks.highlight.as_deref(),
        MarkKind::Color => marks.color.as_deref(),
        _ => None,
    }
}

/// An inline object in rich text, such as a mention: its kind and its
/// attributes. It takes one U+FFFC character of the text.
#[derive(Clone, Copy, Debug)]
pub struct InlineAtom<'a> {
    at: usize,
    len: usize,
    atom: &'a Atom,
}

impl<'a> InlineAtom<'a> {
    /// What it is, as `mention`.
    pub fn kind(&self) -> &'a str {
        &self.atom.kind
    }

    /// Where it is, in bytes of the whole text.
    pub fn range(&self) -> Range<usize> {
        self.at..self.at + self.len
    }

    /// One attribute, by name.
    pub fn attr(&self, name: &str) -> Option<&'a PropValue> {
        self.atom.attrs.get(name)
    }

    /// Every attribute, in the order of their names.
    pub fn attrs(&self) -> impl Iterator<Item = (&'a str, &'a PropValue)> + use<'a> {
        self.atom.attrs.iter().map(|(name, value)| (name.as_str(), value))
    }

    /// The date it holds, when it is a date: a mention of kind `date`
    /// whose ID reads as one.
    pub fn date(&self) -> Option<editor_model::Date> {
        editor_model::date_of(self.atom)
    }
}
