// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tab and Shift-Tab inside a code block: they indent and outdent the
//! lines the selection touches, by [`CODE_INDENT`], and leave the
//! block where it is.

use editor_model::{Document, InlineText, Intent, Position, Selection, Transaction, kinds};

use crate::build::{ordered, replace_op};

/// What one level of indent is in a code block.
pub const CODE_INDENT: &str = "  ";

/// The code block a text selection lies in, when both ends are in the
/// same one.
pub fn code_block_of(doc: &Document, selection: &Selection) -> Option<editor_model::BlockId> {
    let (start, end) = ordered(doc, selection)?;
    let block = doc.get(start.block)?;
    (start.block == end.block && block.kind.is(kinds::CODE)).then_some(start.block)
}

/// Tab inside a code block. With a caret, puts [`CODE_INDENT`] at the
/// caret; with a range, indents every line the range touches. `None`
/// when the selection is not inside one code block.
pub fn indent_code(doc: &Document, selection: &Selection) -> Option<Transaction> {
    let id = code_block_of(doc, selection)?;
    let (start, end) = ordered(doc, selection)?;
    let text = doc.get(id)?.content.text().to_string();
    let unit = CODE_INDENT.len();
    if start.offset == end.offset {
        let with = InlineText::plain(CODE_INDENT);
        let op = replace_op(doc, id, start.offset..start.offset, with)?;
        let caret = Selection::caret(id, start.offset + unit);
        return Some(Transaction::new(Intent::Command).op(op).select(caret));
    }
    let starts = line_starts(&text, start.offset, end.offset);
    let mut tx = Transaction::new(Intent::Command);
    for at in starts.iter().rev() {
        tx.ops.push(replace_op(doc, id, *at..*at, InlineText::plain(CODE_INDENT))?);
    }
    let moved = |offset: usize| offset + unit * starts.iter().filter(|at| **at <= offset).count();
    Some(tx.select(shifted(selection, moved)))
}

/// Shift-Tab inside a code block: takes up to one [`CODE_INDENT`] of
/// spaces from the start of every line the selection touches. `None`
/// when there is nothing to take or the selection is not inside one
/// code block.
pub fn outdent_code(doc: &Document, selection: &Selection) -> Option<Transaction> {
    let id = code_block_of(doc, selection)?;
    let (start, end) = ordered(doc, selection)?;
    let text = doc.get(id)?.content.text().to_string();
    let cuts: Vec<(usize, usize)> = line_starts(&text, start.offset, end.offset)
        .into_iter()
        .map(|at| {
            let spaces = text[at..].bytes().take(CODE_INDENT.len()).take_while(|b| *b == b' ');
            (at, spaces.count())
        })
        .filter(|(_, len)| *len > 0)
        .collect();
    if cuts.is_empty() {
        return None;
    }
    let mut tx = Transaction::new(Intent::Command);
    for (at, len) in cuts.iter().rev() {
        tx.ops.push(replace_op(doc, id, *at..*at + *len, InlineText::plain(""))?);
    }
    let moved = |offset: usize| {
        let taken: usize = cuts
            .iter()
            .filter(|(at, _)| *at < offset)
            .map(|(at, len)| (*len).min(offset - at))
            .sum();
        offset - taken
    };
    Some(tx.select(shifted(selection, moved)))
}

/// The starts of the lines that `start..end` touches in `text`. A range
/// that ends at the start of a line does not touch that line, unless
/// it is empty.
fn line_starts(text: &str, start: usize, end: usize) -> Vec<usize> {
    let first = text[..start].rfind('\n').map_or(0, |at| at + 1);
    let mut starts = vec![first];
    for (at, _) in text[start..end].match_indices('\n') {
        let next = start + at + 1;
        if next < end {
            starts.push(next);
        }
    }
    starts
}

/// `selection` with each end's offset moved by `moved`.
fn shifted(selection: &Selection, moved: impl Fn(usize) -> usize) -> Selection {
    match selection {
        Selection::Text { anchor, head } => {
            let at = |p: &Position| {
                let mut p = *p;
                p.offset = moved(p.offset);
                p
            };
            Selection::Text { anchor: at(anchor), head: at(head) }
        }
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::line_starts;

    #[test]
    fn lines_a_range_touches() {
        let text = "ab\ncd\nef";
        assert_eq!(line_starts(text, 1, 1), vec![0]);
        assert_eq!(line_starts(text, 1, 4), vec![0, 3]);
        assert_eq!(line_starts(text, 1, 6), vec![0, 3], "ends at the start of a line");
        assert_eq!(line_starts(text, 4, 8), vec![3, 6]);
    }
}
