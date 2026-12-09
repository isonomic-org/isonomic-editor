// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding text in a document, and replacing what was found.

use std::collections::{HashMap, VecDeque};
use std::ops::Range;

use editor_model::{
    ATOM_CHAR, BlockId, Content, Document, InlineText, Intent, Op, Run, Selection, Transaction,
    is_grapheme_boundary,
};

use crate::build::past_grapheme;

/// Every place `query` occurs, in document order, ignoring case. A
/// match lies inside one block and never overlaps the one before it.
/// Its ends are grapheme boundaries, so it can be selected as it is.
/// The text of a block of an unknown type is never searched.
pub fn find_text(doc: &Document, query: &str) -> Vec<(BlockId, Range<usize>)> {
    let needle: Vec<char> = query.chars().flat_map(fold).collect();
    let mut found = Vec::new();
    if needle.is_empty() {
        return found;
    }
    for id in doc.flat() {
        let Some(block) = doc.get(id).filter(|_| doc.edits_text(id)) else { continue };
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

/// The matches [`replace_matches`] would replace, by block in the
/// order the blocks first appear and by offset within a block. A match
/// is left out when its block is gone or holds no text the editor
/// edits (a block of an unknown type), when it lies
/// outside the text or off a grapheme boundary, when it is empty, or
/// when it overlaps the one kept before it.
pub fn replaceable_matches(
    doc: &Document,
    matches: &[(BlockId, Range<usize>)],
) -> Vec<(BlockId, Vec<Range<usize>>)> {
    let mut by_block: Vec<(BlockId, Vec<Range<usize>>)> = Vec::new();
    let mut place: HashMap<BlockId, usize> = HashMap::new();
    for (id, range) in matches {
        match place.get(id) {
            Some(at) => by_block[*at].1.push(range.clone()),
            None => {
                place.insert(*id, by_block.len());
                by_block.push((*id, vec![range.clone()]));
            }
        }
    }
    let mut out = Vec::new();
    for (id, mut ranges) in by_block {
        let Some(block) = doc.get(id).filter(|_| doc.edits_text(id)) else { continue };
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
        let text = block.content.text();
        let mut after = String::with_capacity(text.len());
        let mut at = 0;
        for range in &kept {
            after.push_str(&text[at..range.start]);
            after.push_str(with);
            at = range.end;
        }
        after.push_str(&text[at..]);
        let end = past_grapheme(&after, end);
        caret = Some(Selection::caret(id, end));
        let mut ops = grouped(&block.content, &kept, with);
        ops.reverse();
        for (range, replacement) in spread(ops) {
            tx.ops.push(Op::ReplaceText { id, range, with: replacement });
        }
    }
    tx.selection = caret;
    (!tx.ops.is_empty()).then_some(tx)
}

/// The ops' ranges and texts for one block, last first, each range in
/// the block's text as it was. Matches that touch go in one op: a
/// replacement can join with the start of the one after it into a
/// single grapheme, which would leave the end of the match before it
/// inside that grapheme. Other matches keep an op each, so text between
/// matches is never taken out and put back, and edits another replica
/// makes to it at the same time, and anchors in it, stay. Each op then
/// starts and ends in text no other op changes, on a grapheme boundary,
/// as [`replaceable_matches`] keeps no match off one.
fn grouped(
    content: &Content,
    kept: &[Range<usize>],
    with: &str,
) -> Vec<(Range<usize>, InlineText)> {
    // Built from the last match back, each group's matches last first.
    let mut groups: Vec<Vec<Range<usize>>> = Vec::new();
    for range in kept.iter().rev() {
        match groups.last_mut() {
            Some(group) if group.last().is_some_and(|next| next.start == range.end) => {
                group.push(range.clone())
            }
            _ => groups.push(vec![range.clone()]),
        }
    }
    groups
        .into_iter()
        .map(|mut group| {
            group.reverse();
            span_text(content, &group, with)
        })
        .collect()
}

/// The ops of one block, given first to last with ranges in the
/// block's text as it was, in the order they are applied: middle first,
/// then the middles of the halves on either side, and so on, each range
/// moved by what the ops before it in the text grew it. The replicated
/// text takes an edit in time that grows with the unbroken stretch of
/// text it falls in, so edits from one end cost the square of their
/// count, and in this order about the count times its logarithm. The
/// ops do not overlap, so any order gives the same text.
fn spread(ops: Vec<(Range<usize>, InlineText)>) -> Vec<(Range<usize>, InlineText)> {
    let mut order = Vec::with_capacity(ops.len());
    let mut halves = VecDeque::from([(0, ops.len())]);
    while let Some((low, high)) = halves.pop_front() {
        if low < high {
            let middle = low + (high - low) / 2;
            order.push(middle);
            halves.push_back((low, middle));
            halves.push_back((middle + 1, high));
        }
    }
    // What the ops applied so far grew the text by, summed by place in
    // a Fenwick tree, so each shift costs a logarithm.
    let mut grown = vec![0isize; ops.len() + 1];
    let mut slots: Vec<Option<(Range<usize>, InlineText)>> = ops.into_iter().map(Some).collect();
    let mut out = Vec::with_capacity(slots.len());
    for at in order {
        let Some((range, with)) = slots[at].take() else { continue };
        let mut shift = 0isize;
        let mut i = at;
        while i > 0 {
            shift += grown[i];
            i &= i - 1;
        }
        let delta = with.len() as isize - range.len() as isize;
        let mut i = at + 1;
        while i < grown.len() {
            grown[i] += delta;
            i += 1 << i.trailing_zeros();
        }
        let start = range.start.saturating_add_signed(shift);
        out.push((start..start + range.len(), with));
    }
    out
}

/// The span a group covers and what goes in its place: each match's
/// replacement, styled as the match's first character, with the text
/// between matches kept as it is. One pass over the group's text.
fn span_text(content: &Content, group: &[Range<usize>], with: &str) -> (Range<usize>, InlineText) {
    let (Some(first), Some(last)) = (group.first(), group.last()) else {
        return (0..0, InlineText::new());
    };
    let span = first.start..last.end;
    let Content::Inline(inline) = content else {
        let text = content.text();
        let mut out = String::new();
        let mut at = span.start;
        for range in group {
            out.push_str(&text[at..range.start]);
            out.push_str(with);
            at = range.end;
        }
        return (span, InlineText::plain(&out));
    };
    let original = inline.slice(span.clone());
    let mut spans = original.spans().peekable();
    let (mut text, mut runs) = (String::new(), Vec::new());
    let mut at = span.start;
    for range in group {
        // The text before the match, run by run.
        let (start, end) = (range.start - span.start, range.end - span.start);
        while let Some((piece, run)) = spans.peek() {
            let from = piece.start.max(at - span.start);
            let to = piece.end.min(start);
            if from < to {
                runs.push(Run { len: to - from, ..(*run).clone() });
            }
            if piece.end > start {
                break;
            }
            spans.next();
        }
        text.push_str(&original.text()[at - span.start..start]);
        // The replacement, with the marks of the match's first character.
        let marks = spans.peek().map(|(_, run)| run.marks.clone()).unwrap_or_default();
        if !with.is_empty() {
            runs.push(Run { len: with.len(), marks, atom: None });
            text.push_str(with);
        }
        while spans.peek().is_some_and(|(piece, _)| piece.end <= end) {
            spans.next();
        }
        at = range.end;
    }
    let out = InlineText::from_runs(text, runs).unwrap_or_else(|_| {
        // Not reached for a valid text; rebuilt piece by piece instead.
        let mut out = InlineText::new();
        let mut at = span.start;
        for range in group {
            out.append(&inline.slice(at..range.start));
            let marks = inline.slice(range.clone()).runs().first().map(|run| run.marks.clone());
            out.append(&InlineText::styled(with, marks.unwrap_or_default()));
            at = range.end;
        }
        out
    });
    (span, out)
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
    fn touching_matches_go_in_one_op() {
        let ops = grouped(&inline("aa"), &[0..1, 1..2], "\u{301}");
        assert_eq!(ranges(&ops), vec![0..2]);
        assert_eq!(ops[0].1.text(), "\u{301}\u{301}");
    }

    #[test]
    fn matches_apart_keep_an_op_each() {
        let ops = grouped(&inline("a a"), &[0..1, 2..3], "xy");
        assert_eq!(ranges(&ops), [2..3, 0..1]);
    }

    #[test]
    fn spread_ops_apply_to_the_same_text() {
        let text = "ab cd ".repeat(50);
        let kept: Vec<Range<usize>> = (0..50).map(|at| at * 6 + 3..at * 6 + 5).collect();
        let mut ops = grouped(&inline(&text), &kept, "XYZ");
        ops.reverse();
        let ops = spread(ops);
        assert_ne!(ops[0].0, 3..5, "middle first");
        let mut out = InlineText::plain(&text);
        for (range, with) in &ops {
            out.replace(range.clone(), with).unwrap();
        }
        assert_eq!(out.text(), text.replace("cd", "XYZ"));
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
