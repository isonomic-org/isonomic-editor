// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding text in a document: in the text of its blocks and in the
//! cells of its tables.

use std::ops::Range;

use editor_model::{BlockId, CellKey, Document, Selection, is_grapheme_boundary};

use crate::cell::table_of;

/// Where a match lies: in a block's text, or in the text of a table's
/// cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FoundIn {
    /// The text of a block.
    Block(BlockId),
    /// The text of a cell of the table block `table`.
    Cell { table: BlockId, cell: CellKey },
}

impl FoundIn {
    /// The block the match is in: the table, for a cell.
    pub fn block(&self) -> BlockId {
        match self {
            Self::Block(id) | Self::Cell { table: id, .. } => *id,
        }
    }
}

/// A match of find: where it is, and its range of that text.
pub type Found = (FoundIn, Range<usize>);

/// Every place `query` occurs in a block's text, in document order,
/// ignoring case. A match lies inside one block and never overlaps the
/// one before it. Its ends are grapheme boundaries, so it can be
/// selected as it is. The text of a block of an unknown type is never
/// searched, nor are table cells: [`find_all`] searches those too.
pub fn find_text(doc: &Document, query: &str) -> Vec<(BlockId, Range<usize>)> {
    let found = find_all(doc, query).into_iter();
    found
        .filter_map(|(at, range)| matches!(at, FoundIn::Block(_)).then(|| (at.block(), range)))
        .collect()
}

/// Every place `query` occurs, in document order, ignoring case: in the
/// text of each block and, in a table, in each cell, row by row and
/// within a row column by column. A match lies inside one text and
/// never overlaps the one before it, and its ends are grapheme
/// boundaries. Blocks of an unknown type, tables from a newer version
/// and held-back cells are not searched; a cell whose row is not read
/// yet reads as empty, so whoever finds in a store with rows not read
/// reads them first (B36).
pub fn find_all(doc: &Document, query: &str) -> Vec<Found> {
    let needle = Needle::new(query);
    match needle.is_empty() {
        true => Vec::new(),
        false => doc.flat().into_iter().flat_map(|id| needle.find_in(doc, id)).collect(),
    }
}

/// A query as find compares it, folded once, to look for in one block
/// after another: what an incremental or background search reuses.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Needle(Vec<char>);

impl Needle {
    pub fn new(query: &str) -> Self {
        Self(query.chars().flat_map(fold).collect())
    }

    /// Whether it finds nothing anywhere.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The matches in one block, as [`find_all`] lists them there: in
    /// its text, or in a table's cells row by row. Its children are not
    /// searched. Nothing for a block that is not there.
    pub fn find_in(&self, doc: &Document, id: BlockId) -> Vec<Found> {
        let mut found = Vec::new();
        if self.is_empty() {
            return found;
        }
        let mut search = |at: FoundIn, text: &str| {
            let mut from = 0;
            while let Some(range) = next_match(text, from, &self.0) {
                from = range.end;
                found.push((at, range));
            }
        };
        if let Some(block) = doc.get(id).filter(|_| doc.edits_text(id)) {
            search(FoundIn::Block(id), block.content.text());
        } else if let Some(table) = table_of(doc, id) {
            for (cell, text) in table.filled_cells() {
                if !table.held_back(cell) {
                    search(FoundIn::Cell { table: id, cell }, text.text());
                }
            }
        }
        found
    }
}

/// The one range of text a selection covers, as a match would: a range
/// within one block's text, or a caret or range in a cell. `None` for
/// a selection across blocks or of whole blocks or cells.
pub fn selection_found(doc: &Document, selection: &Selection) -> Option<Found> {
    match selection {
        Selection::Text { .. } => match crate::build::block_ranges(doc, selection).as_slice() {
            [(id, range)] => Some((FoundIn::Block(*id), range.clone())),
            _ => None,
        },
        Selection::CellText { table, cell, anchor, head, .. } => Some((
            FoundIn::Cell { table: *table, cell: *cell },
            *anchor.min(head)..*anchor.max(head),
        )),
        _ => None,
    }
}

fn next_match(text: &str, from: usize, needle: &[char]) -> Option<Range<usize>> {
    let first = *needle.first()?;
    text.get(from..)?.char_indices().find_map(|(at, character)| {
        // Most characters cannot start a match: an ASCII one that is
        // not the first of the needle in either case is passed over
        // without folding.
        if character.is_ascii() && character.to_ascii_lowercase() != first {
            return None;
        }
        let start = from + at;
        let end = match_at(text, start, needle)?;
        (is_grapheme_boundary(text, start) && is_grapheme_boundary(text, end)).then_some(start..end)
    })
}

/// Where a match starting at `start` ends. A character whose lower
/// case is several characters has to match all of them.
fn match_at(text: &str, start: usize, needle: &[char]) -> Option<usize> {
    let mut matched = 0;
    for (at, character) in text.get(start..)?.char_indices() {
        for lower in fold(character) {
            if needle.get(matched) != Some(&lower) {
                return None;
            }
            matched += 1;
        }
        if matched == needle.len() {
            return Some(start + at + character.len_utf8());
        }
    }
    None
}

/// A character as find compares it: in lower case, with the
/// word-final sigma taken as the ordinary one, since lowering a capital
/// sigma one character at a time always gives the ordinary one.
fn fold(character: char) -> impl Iterator<Item = char> {
    character.to_lowercase().map(|lower| if lower == 'ς' { 'σ' } else { lower })
}
