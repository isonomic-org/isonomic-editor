// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::ops::Range;

use editor_model::{
    BlockId, CellKey, Content, Document, InlineText, Intent, Mark, MarkKind, Op, Selection,
    Transaction,
};

use crate::build::{block_ranges, ceil_grapheme, content, floor_grapheme};
use crate::cell::{cell_at, cells_at, table_of};

/// Text that takes marks: a block's, or a table cell's.
#[derive(Clone, Copy, Debug)]
enum Span {
    Block(BlockId),
    Cell(BlockId, CellKey),
}

impl Span {
    fn inline(self, doc: &Document) -> Option<&InlineText> {
        match self {
            Self::Block(id) => match content(doc, id) {
                Some(Content::Inline(inline)) => Some(inline),
                _ => None,
            },
            Self::Cell(table, cell) => table_of(doc, table)?.cell(cell),
        }
    }

    fn add(self, range: Range<usize>, mark: Mark) -> Op {
        match self {
            Self::Block(id) => Op::AddMark { id, range, mark },
            Self::Cell(table, cell) => Op::AddCellMark { table, cell, range, mark },
        }
    }

    fn remove(self, range: Range<usize>, kind: MarkKind) -> Op {
        match self {
            Self::Block(id) => Op::RemoveMark { id, range, kind },
            Self::Cell(table, cell) => Op::RemoveCellMark { table, cell, range, kind },
        }
    }
}

fn covers(doc: &Document, ranges: &[(Span, Range<usize>)], kind: MarkKind) -> bool {
    ranges.iter().all(|(span, range)| {
        span.inline(doc).is_some_and(|inline| inline.range_has(range.clone(), kind))
    })
}

/// The text the selection covers in blocks that hold marks. A block
/// from a newer version is left out: it is not edited here, and the
/// rest of the selection still takes or loses the mark. In a cell, the
/// selected range of its text; with cells selected, all the text of
/// each of them.
fn marked_ranges(doc: &Document, selection: &Selection) -> Vec<(Span, Range<usize>)> {
    let whole = |span: Span| (span, 0..span.inline(doc).map_or(0, InlineText::len));
    let ranges: Vec<(Span, Range<usize>)> = match selection {
        Selection::CellText { .. } => cell_at(doc, selection)
            .map(|at| (Span::Cell(at.table, at.cell), at.range()))
            .into_iter()
            .collect(),
        Selection::Cells { .. } => cells_at(doc, selection)
            .map(|at| {
                let table = at.table;
                at.cells.into_iter().map(|cell| whole(Span::Cell(table, cell))).collect()
            })
            .unwrap_or_default(),
        _ => block_ranges(doc, selection)
            .into_iter()
            .filter(|(id, _)| !doc.is_newer(*id))
            .map(|(id, range)| (Span::Block(id), range))
            .collect(),
    };
    ranges
        .into_iter()
        .filter(|(span, range)| range.start < range.end && span.inline(doc).is_some())
        .map(|(span, range)| {
            // An end inside a grapheme takes in the whole grapheme.
            let text = span.inline(doc).map_or("", InlineText::text);
            (span, floor_grapheme(text, range.start)..ceil_grapheme(text, range.end))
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
    for (span, range) in &ranges {
        let inline = span.inline(doc)?;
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
    for (span, range) in ranges {
        let Some(inline) = span.inline(doc) else { continue };
        let mut at = range.start;
        for run in inline.slice(range.clone()).runs() {
            let end = at + run.len;
            if run.marks.highlight.is_none() && at < end {
                tx.ops.push(span.add(at..end, mark.clone()));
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
    for (span, range) in ranges {
        tx.ops.push(if remove {
            span.remove(range, kind)
        } else {
            span.add(range, Mark::new(kind, value))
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
            for (span, range) in marked_ranges(doc, selection) {
                tx.ops.push(span.remove(range, kind));
            }
            (!tx.ops.is_empty()).then_some(tx)
        }
    }
}
