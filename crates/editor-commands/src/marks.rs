// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::ops::Range;

use editor_model::{
    BlockId, Content, Document, Intent, Mark, MarkKind, Op, Selection, Transaction,
};

use crate::build::{block_ranges, ceil_grapheme, content, floor_grapheme};

fn covers(doc: &Document, ranges: &[(BlockId, Range<usize>)], kind: MarkKind) -> bool {
    ranges.iter().all(|(id, range)| match content(doc, *id) {
        Some(Content::Inline(inline)) => inline.range_has(range.clone(), kind),
        _ => false,
    })
}

/// The text the selection covers in blocks that hold marks. A block
/// from a newer version is left out: it is not edited here, and the
/// rest of the selection still takes or loses the mark.
fn marked_ranges(doc: &Document, selection: &Selection) -> Vec<(BlockId, Range<usize>)> {
    block_ranges(doc, selection)
        .into_iter()
        .filter(|(id, range)| {
            range.start < range.end
                && matches!(content(doc, *id), Some(Content::Inline(_)))
                && !doc.is_newer(*id)
        })
        .map(|(id, range)| {
            // An end inside a grapheme takes in the whole grapheme.
            let text = content(doc, id).map_or("", Content::text);
            (id, floor_grapheme(text, range.start)..ceil_grapheme(text, range.end))
        })
        .collect()
}

/// Whether all of the selected text has the mark, which is when
/// [`toggle_mark`] would take it away. A caret has none.
pub fn selection_has(doc: &Document, selection: &Selection, kind: MarkKind) -> bool {
    let ranges = marked_ranges(doc, selection);
    !ranges.is_empty() && covers(doc, &ranges, kind)
}

/// The value of a valued mark (a link, a highlight or a color) when
/// every selected character has the mark with that same value. Text
/// with two colors, or with the mark on only part of it, has none.
pub fn selection_value(doc: &Document, selection: &Selection, kind: MarkKind) -> Option<String> {
    let ranges = marked_ranges(doc, selection);
    let mut shared: Option<String> = None;
    for (id, range) in &ranges {
        let Some(Content::Inline(inline)) = content(doc, *id) else { return None };
        for run in inline.slice(range.clone()).runs() {
            let value = run.marks.get(kind)?.value()?.to_owned();
            match &shared {
                Some(seen) if *seen != value => return None,
                Some(_) => {}
                None => shared = Some(value),
            }
        }
    }
    shared
}

/// Highlights the selected text in `color`, or takes the highlight
/// away when all of it is highlighted. Text that already has a
/// highlight of its own keeps it: only the parts with none take
/// `color`, so a named color read from another editor survives.
pub fn toggle_highlight(doc: &Document, selection: &Selection, color: &str) -> Option<Transaction> {
    let ranges = marked_ranges(doc, selection);
    if ranges.is_empty() {
        return None;
    }
    if covers(doc, &ranges, MarkKind::Highlight) {
        return toggle_mark(doc, selection, MarkKind::Highlight, None);
    }
    let mut tx = Transaction::new(Intent::Command).select(selection.clone());
    let mark = Mark::Highlight(color.to_owned());
    for (id, range) in ranges {
        let Some(Content::Inline(inline)) = content(doc, id) else { continue };
        let mut at = range.start;
        for run in inline.slice(range.clone()).runs() {
            let end = at + run.len;
            if run.marks.highlight.is_none() && at < end {
                tx.ops.push(Op::AddMark { id, range: at..end, mark: mark.clone() });
            }
            at = end;
        }
    }
    Some(tx)
}

/// Adds the mark to the selected text, or removes it when all of the
/// selection already has it. A caret selects nothing, so there is
/// nothing to toggle; pending marks are the view's concern.
pub fn toggle_mark(
    doc: &Document,
    selection: &Selection,
    kind: MarkKind,
    value: Option<&str>,
) -> Option<Transaction> {
    let ranges = marked_ranges(doc, selection);
    if ranges.is_empty() {
        return None;
    }
    let all = covers(doc, &ranges, kind);
    let remove = all && (value.is_none() || !kind.has_value());
    let mut tx = Transaction::new(Intent::Command).select(selection.clone());
    for (id, range) in ranges {
        tx.ops.push(if remove {
            Op::RemoveMark { id, range, kind }
        } else {
            Op::AddMark { id, range, mark: Mark::new(kind, value) }
        });
    }
    Some(tx)
}

/// Links the selected text to `url`, or removes its link with `None`.
pub fn set_link(doc: &Document, selection: &Selection, url: Option<&str>) -> Option<Transaction> {
    set_valued(doc, selection, MarkKind::Link, url)
}

/// Colors the selected text `color`, over any color it had, or takes
/// its color away with `None`. The color is a name the view maps to
/// one of its theme's colors.
pub fn set_color(
    doc: &Document,
    selection: &Selection,
    color: Option<&str>,
) -> Option<Transaction> {
    set_valued(doc, selection, MarkKind::Color, color)
}

/// Sets a mark that carries a value on the selected text, or removes
/// it with `None`.
fn set_valued(
    doc: &Document,
    selection: &Selection,
    kind: MarkKind,
    value: Option<&str>,
) -> Option<Transaction> {
    match value {
        Some(value) => toggle_mark(doc, selection, kind, Some(value)),
        None => {
            let mut tx = Transaction::new(Intent::Command).select(selection.clone());
            for (id, range) in marked_ranges(doc, selection) {
                tx.ops.push(Op::RemoveMark { id, range, kind });
            }
            (!tx.ops.is_empty()).then_some(tx)
        }
    }
}
