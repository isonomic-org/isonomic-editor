// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::ops::Range;

use editor_model::{
    BlockId, Content, Document, Intent, Mark, MarkKind, Op, Selection, Transaction,
};

use crate::build::{block_ranges, content};

fn covers(doc: &Document, ranges: &[(BlockId, Range<usize>)], kind: MarkKind) -> bool {
    ranges.iter().all(|(id, range)| match content(doc, *id) {
        Some(Content::Inline(inline)) => inline.range_has(range.clone(), kind),
        _ => false,
    })
}

/// The text the selection covers in blocks that hold marks.
fn marked_ranges(doc: &Document, selection: &Selection) -> Vec<(BlockId, Range<usize>)> {
    block_ranges(doc, selection)
        .into_iter()
        .filter(|(id, range)| {
            range.start < range.end && matches!(content(doc, *id), Some(Content::Inline(_)))
        })
        .collect()
}

/// Whether all of the selected text has the mark, which is when
/// [`toggle_mark`] would take it away. A caret has none.
pub fn selection_has(doc: &Document, selection: &Selection, kind: MarkKind) -> bool {
    let ranges = marked_ranges(doc, selection);
    !ranges.is_empty() && covers(doc, &ranges, kind)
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
            for (id, range) in block_ranges(doc, selection) {
                if range.start < range.end && matches!(content(doc, id), Some(Content::Inline(_))) {
                    tx.ops.push(Op::RemoveMark { id, range, kind });
                }
            }
            (!tx.ops.is_empty()).then_some(tx)
        }
    }
}
