// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding text in a document, and replacing what was found.

use std::ops::Range;

use editor_model::{
    ATOM_CHAR, BlockId, Content, Document, InlineText, Intent, Op, Selection, Transaction,
    is_grapheme_boundary, next_grapheme,
};

/// Every place `query` occurs, in document order, ignoring case. A
/// match lies inside one block and never overlaps the one before it.
/// Its ends are grapheme boundaries, so it can be selected as it is.
pub fn find_text(doc: &Document, query: &str) -> Vec<(BlockId, Range<usize>)> {
    let needle: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    let mut found = Vec::new();
    if needle.is_empty() {
        return found;
    }
    for id in doc.flat() {
        let Some(block) = doc.get(id).filter(|block| block.content.has_text()) else { continue };
        let text = block.content.text();
        let mut from = 0;
        while let Some(range) = next_match(text, from, &needle) {
            from = range.end;
            found.push((id, range));
        }
    }
    found
}

fn next_match(text: &str, from: usize, needle: &[char]) -> Option<Range<usize>> {
    text.get(from..)?.char_indices().find_map(|(at, _)| {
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
        for lower in character.to_lowercase() {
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

/// The matches [`replace_matches`] would replace, by block in the
/// order the blocks first appear and by offset within a block. A match
/// is left out when its block is gone or holds no text, when it lies
/// outside the text or off a grapheme boundary, when it is empty, or
/// when it overlaps the one kept before it.
pub fn replaceable_matches(
    doc: &Document,
    matches: &[(BlockId, Range<usize>)],
) -> Vec<(BlockId, Vec<Range<usize>>)> {
    let mut by_block: Vec<(BlockId, Vec<Range<usize>>)> = Vec::new();
    for (id, range) in matches {
        match by_block.iter_mut().find(|(block, _)| block == id) {
            Some((_, ranges)) => ranges.push(range.clone()),
            None => by_block.push((*id, vec![range.clone()])),
        }
    }
    let mut out = Vec::new();
    for (id, mut ranges) in by_block {
        let Some(block) = doc.get(id).filter(|block| block.content.has_text()) else { continue };
        let text = block.content.text();
        ranges.sort_by_key(|range| (range.start, range.end));
        let mut kept: Vec<Range<usize>> = Vec::new();
        for range in ranges {
            let fits = range.start < range.end
                && range.end <= text.len()
                && is_grapheme_boundary(text, range.start)
                && is_grapheme_boundary(text, range.end);
            if fits && kept.last().is_none_or(|last| last.end <= range.start) {
                kept.push(range);
            }
        }
        if !kept.is_empty() {
            out.push((id, kept));
        }
    }
    out
}

/// Replaces each of `matches` with `with`, in one transaction, so one
/// undo step takes all of them back. Each replacement takes the marks
/// of the first character it replaces. Only the matches
/// [`replaceable_matches`] keeps are replaced. The caret goes to the
/// end of the last replacement. `None` when nothing is left to replace.
pub fn replace_matches(
    doc: &Document,
    matches: &[(BlockId, Range<usize>)],
    with: &str,
) -> Option<Transaction> {
    let mut tx = Transaction::new(Intent::Command);
    let mut caret = None;
    for (id, kept) in replaceable_matches(doc, matches) {
        let Some(block) = doc.get(id) else { continue };
        let Some(last) = kept.last() else { continue };
        // Plain text keeps no atoms, so neither does what goes into it.
        let plain;
        let with = match &block.content {
            Content::Inline(_) => with,
            _ => {
                plain = with.chars().filter(|ch| *ch != ATOM_CHAR).collect::<String>();
                plain.as_str()
            }
        };
        // Where the last replacement ends once every one before it in
        // the block has changed length.
        let grown: isize = kept.iter().map(|r| with.len() as isize - r.len() as isize).sum();
        let end = (last.end as isize + grown) as usize;
        // The replacement can join with the text after it into one
        // grapheme; the caret goes past all of it.
        let mut after = block.content.text().to_owned();
        for range in kept.iter().rev() {
            after.replace_range(range.clone(), with);
        }
        let end = match is_grapheme_boundary(&after, end) {
            true => end,
            false => next_grapheme(&after, end),
        };
        caret = Some(Selection::caret(id, end));
        // Last first, so the offsets of the ones before stay put.
        for range in kept.into_iter().rev() {
            let replacement = match &block.content {
                Content::Inline(inline) => {
                    let marks =
                        inline.slice(range.clone()).runs().first().map(|run| run.marks.clone());
                    InlineText::styled(with, marks.unwrap_or_default())
                }
                _ => InlineText::plain(with),
            };
            tx.ops.push(Op::ReplaceText { id, range, with: replacement });
        }
    }
    tx.selection = caret;
    (!tx.ops.is_empty()).then_some(tx)
}
