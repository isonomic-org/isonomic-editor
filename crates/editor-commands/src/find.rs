// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding text in a document, and replacing what was found.

use std::ops::Range;

use editor_model::{
    ATOM_CHAR, BlockId, Content, Document, InlineText, Intent, Op, Selection, Transaction,
    is_grapheme_boundary,
};

use crate::build::past_grapheme;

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
        let end = past_grapheme(&after, end);
        caret = Some(Selection::caret(id, end));
        for (range, replacement) in grouped(&block.content, &kept, with) {
            tx.ops.push(Op::ReplaceText { id, range, with: replacement });
        }
    }
    tx.selection = caret;
    (!tx.ops.is_empty()).then_some(tx)
}

/// The ops' ranges and texts for one block, last first so the offsets
/// of the ones before stay put. A replacement can join with the start of
/// the one after it into a single grapheme, which leaves the end of the
/// match before it inside that grapheme: such a match goes in one op with
/// the one after it. If the ranges would still be refused, the whole span
/// from the first match to the last goes in as one op.
fn grouped(
    content: &Content,
    kept: &[Range<usize>],
    with: &str,
) -> Vec<(Range<usize>, InlineText)> {
    let fits = |range: &Range<usize>, text: &str| {
        is_grapheme_boundary(text, range.start) && is_grapheme_boundary(text, range.end)
    };
    // Built from the last match back, each group's matches in order.
    let mut groups: Vec<Vec<Range<usize>>> = Vec::new();
    let mut text = content.text().to_owned();
    for range in kept.iter().rev() {
        match groups.last_mut() {
            Some(group) if !fits(range, &text) && group[0].start == range.end => {
                group.insert(0, range.clone())
            }
            _ => groups.push(vec![range.clone()]),
        }
        text.replace_range(range.clone(), with);
    }
    // Check the ops as the document will: each against the text the
    // ones after it leave.
    let mut text = content.text().to_owned();
    let valid = groups.iter().all(|group| {
        let span = group[0].start..group[group.len() - 1].end;
        let ok = fits(&span, &text);
        text.replace_range(span, &with.repeat(group.len()));
        ok
    });
    if !valid {
        groups = vec![kept.to_vec()];
    }
    groups.iter().map(|group| span_text(content, group, with)).collect()
}

/// The span a group covers and what goes in its place: each match's
/// replacement, styled as the match's first character, with the text
/// between matches kept as it is.
fn span_text(content: &Content, group: &[Range<usize>], with: &str) -> (Range<usize>, InlineText) {
    let mut out = InlineText::new();
    let mut at = group[0].start;
    for range in group {
        let piece = |range: Range<usize>, with: Option<&str>| match content {
            Content::Inline(inline) => {
                let original = inline.slice(range);
                match with {
                    Some(with) => {
                        let marks = original.runs().first().map(|run| run.marks.clone());
                        InlineText::styled(with, marks.unwrap_or_default())
                    }
                    None => original,
                }
            }
            other => InlineText::plain(with.unwrap_or(&other.text()[range])),
        };
        if at < range.start {
            out.append(&piece(at..range.start, None));
        }
        out.append(&piece(range.clone(), Some(with)));
        at = range.end;
    }
    (group[0].start..at, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use editor_model::{Atom, Mark, Marks, Props};

    fn inline(text: &str) -> Content {
        Content::Inline(InlineText::plain(text))
    }

    fn ranges(ops: &[(Range<usize>, InlineText)]) -> Vec<Range<usize>> {
        ops.iter().map(|(range, _)| range.clone()).collect()
    }

    #[test]
    fn only_matches_a_replacement_joins_go_in_one_op() {
        let text = inline("aa a");
        assert_eq!(ranges(&grouped(&text, &[0..1, 1..2, 3..4], "x")), [3..4, 1..2, 0..1]);
        let ops = grouped(&text, &[0..1, 1..2, 3..4], "\u{301}");
        assert_eq!(ranges(&ops), [3..4, 0..2]);
        assert_eq!(ops[1].1.text(), "\u{301}\u{301}");
    }

    #[test]
    fn ranges_still_refused_after_grouping_go_in_as_one_span() {
        // Ranges off grapheme boundaries (each a mark of "e\u{301}"
        // and "x\u{301}") fit no grouping: they go in as one op from
        // the first to the last, with the text between kept.
        let text = inline("e\u{301}x\u{301}");
        let ops = grouped(&text, &[1..3, 4..6], "y");
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].0, 1..6);
        assert_eq!(ops[0].1.text(), "yxy");
        // Ranges that fit keep their own ops.
        assert_eq!(ranges(&grouped(&text, &[0..3, 3..6], "y")), [3..6, 0..3]);
    }

    #[test]
    fn a_span_keeps_the_text_marks_and_atoms_between_matches() {
        let mut rich = InlineText::plain("x");
        let bold = Marks::default().with(Mark::Bold);
        rich.append(&InlineText::styled("b", bold.clone()));
        let atom = Atom { kind: "mention".into(), attrs: Props::new() };
        rich.append(&InlineText::atom(atom, Marks::default()));
        rich.append(&InlineText::plain("x"));
        let content = Content::Inline(rich.clone());
        let end = rich.len();
        let (span, with) = span_text(&content, &[0..1, end - 1..end], "y");
        assert_eq!(span, 0..end);
        assert_eq!(with.text(), format!("yb{ATOM_CHAR}y"));
        assert_eq!(with.runs()[1].marks, bold);
        assert!(with.runs()[2].atom.is_some());
        let (_, plain) = span_text(&Content::Plain("x = x".into()), &[0..1, 4..5], "y");
        assert_eq!(plain.text(), "y = y");
    }
}
