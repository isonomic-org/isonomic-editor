// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The order characters are drawn in where a line mixes directions, and
//! moving a caret through it one character at a time on screen.
//!
//! Positions stay offsets into the stored text. Where two directions meet,
//! one offset has two places on screen: after the character before it, and
//! before the character after it. An [`Affinity`] says which.

use std::ops::Range;

use unicode_bidi::{BidiInfo, Level};
use unicode_segmentation::UnicodeSegmentation as _;

use crate::{Affinity, Direction, has_rtl, next_grapheme, prev_grapheme};

/// How the text a caret moves in is drawn, where the text alone does not
/// say.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    /// The direction the text is set in. `None` takes each line's own,
    /// from its first strong character.
    pub base: Option<Direction>,
    /// The drawn row the caret is on, where the text wraps. `None` takes
    /// the whole line.
    pub row: Option<Range<usize>>,
}

impl Reading {
    /// Whether moving on screen can differ from moving in `text`.
    fn reorders(&self, text: &str) -> bool {
        self.base == Some(Direction::Rtl) || has_rtl(text)
    }
}

/// Where one step of the caret to the left or right goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// To this offset, on this side of it.
    To(usize, Affinity),
    /// Off the end of the text, the way it is read, or with `false` off
    /// its start.
    Leave(bool),
}

/// One grapheme as it is drawn.
struct Cell {
    range: Range<usize>,
    rtl: bool,
}

/// One row of the text, a line between line breaks or a part of one, in
/// the order it is drawn.
struct Line {
    range: Range<usize>,
    /// The line between line breaks it is of.
    whole: Range<usize>,
    cells: Vec<Cell>,
    rtl: bool,
}

impl Line {
    /// The row of `text` that holds `offset`.
    fn of(text: &str, offset: usize, reading: &Reading) -> Self {
        let mut offset = offset.min(text.len());
        while !text.is_char_boundary(offset) {
            offset -= 1;
        }
        let start = text[..offset].rfind('\n').map_or(0, |at| at + 1);
        let end = text[offset..].find('\n').map_or(text.len(), |at| offset + at);
        let line = &text[start..end];
        let rows = reading.row.as_ref();
        let row = rows.filter(|row| start <= row.start && row.start <= row.end && row.end <= end);
        let row = row.filter(|row| text.is_char_boundary(row.start));
        let row = row.filter(|row| text.is_char_boundary(row.end)).cloned().unwrap_or(start..end);
        let base = reading.base.map(|base| if base.is_rtl() { Level::rtl() } else { Level::ltr() });
        let info = BidiInfo::new(line, base);
        let mut cells = Vec::new();
        // A line may still hold other separators, each ending a run of its
        // own; the runs are drawn one after the other.
        for part in &info.paragraphs {
            let from = part.range.start.max(row.start - start);
            let to = part.range.end.min(row.end - start);
            if from >= to {
                continue;
            }
            let levels = info.reordered_levels(part, from..to);
            let logical: Vec<_> = line[from..to]
                .grapheme_indices(true)
                .map(|(at, grapheme)| {
                    let at = from + at;
                    (at..at + grapheme.len(), levels.get(at).copied().unwrap_or(part.level))
                })
                .collect();
            let of_cells: Vec<_> = logical.iter().map(|(_, level)| *level).collect();
            cells.extend(BidiInfo::reorder_visual(&of_cells).into_iter().filter_map(|at| {
                let (range, level) = logical.get(at)?;
                let range = start + range.start..start + range.end;
                Some(Cell { range, rtl: level.is_rtl() })
            }));
        }
        let first = info.paragraphs.first().map(|part| part.level).or(base);
        let rtl = first.is_some_and(|level| level.is_rtl());
        Self { range: row, whole: start..end, cells, rtl }
    }

    /// How many graphemes are drawn left of a caret.
    fn place(&self, offset: usize, side: Affinity) -> usize {
        let after = |cell: &Cell| cell.range.start == offset;
        let before = |cell: &Cell| cell.range.end == offset;
        let find = |side: Affinity| match side {
            Affinity::After => {
                self.cells.iter().position(after).map(|at| at + usize::from(self.cells[at].rtl))
            }
            Affinity::Before => {
                self.cells.iter().position(before).map(|at| at + usize::from(!self.cells[at].rtl))
            }
        };
        let other = match side {
            Affinity::After => Affinity::Before,
            Affinity::Before => Affinity::After,
        };
        find(side).or_else(|| find(other)).unwrap_or(0)
    }
}

/// Where Right (or with `right` false Left) moves a caret at `offset`, on
/// its `side`: over the one grapheme drawn there. At the edge of a row it
/// goes to the row read next or before. `None` when nothing in `text` is
/// drawn right to left, where moving on screen is moving in the text.
pub fn visual_step(
    text: &str,
    offset: usize,
    side: Affinity,
    right: bool,
    reading: &Reading,
) -> Option<Step> {
    if !reading.reorders(text) {
        return None;
    }
    let line = Line::of(text, offset, reading);
    let at = line.place(offset, side);
    let forward = right != line.rtl;
    let crossed =
        if right { line.cells.get(at) } else { at.checked_sub(1).map(|at| &line.cells[at]) };
    if let Some(cell) = crossed {
        // The end of a row that wraps is where the next one starts.
        let last = if right { at + 1 == line.cells.len() } else { at == 1 };
        let wraps = line.range.end < line.whole.end;
        if last && wraps && forward && cell.range.end == line.range.end {
            return Some(Step::To(cell.range.end, Affinity::After));
        }
        // The caret stays beside the grapheme it went over.
        return Some(match cell.rtl == right {
            true => Step::To(cell.range.start, Affinity::After),
            false => Step::To(cell.range.end, Affinity::Before),
        });
    }
    Some(match forward {
        // Over a wrap: past the next character read.
        true if line.range.end < line.whole.end => {
            Step::To(next_grapheme(text, line.range.end), Affinity::Before)
        }
        false if line.range.start > line.whole.start => {
            Step::To(prev_grapheme(text, line.range.start), Affinity::After)
        }
        true if line.whole.end < text.len() => Step::To(line.whole.end + 1, Affinity::After),
        false if line.whole.start > 0 => Step::To(line.whole.start - 1, Affinity::Before),
        _ => Step::Leave(forward),
    })
}

/// Which end of the selected `range` Right (or Left) leaves the caret at:
/// the one drawn further that way, or for a range over several rows the
/// one read later or earlier. `None` as for [`visual_step`].
pub fn visual_collapse(
    text: &str,
    range: Range<usize>,
    right: bool,
    reading: &Reading,
) -> Option<(usize, Affinity)> {
    if !reading.reorders(text) {
        return None;
    }
    let line = Line::of(text, range.start, reading);
    let ends = [(range.start, Affinity::After), (range.end, Affinity::Before)];
    let last = match line.range.start <= range.start && range.end <= line.range.end {
        true => {
            (line.place(range.end, Affinity::Before) > line.place(range.start, Affinity::After))
                == right
        }
        false => right != line.rtl,
    };
    Some(ends[usize::from(last)])
}
