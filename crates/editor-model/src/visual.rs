// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The order characters are drawn in where a line mixes directions, and
//! moving a caret through it one character at a time on screen.
//!
//! Positions stay offsets into the stored text. Where two directions meet,
//! one offset has two places on screen: after the character before it, and
//! before the character after it. An [`Affinity`] says which.

use std::ops::Range;

use unicode_bidi::BidiInfo;
use unicode_segmentation::UnicodeSegmentation as _;

use crate::{Affinity, has_rtl};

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

/// One line of the text, between line breaks, in the order it is drawn.
struct Line {
    range: Range<usize>,
    cells: Vec<Cell>,
    rtl: bool,
}

impl Line {
    /// The line of `text` that holds `offset`.
    fn of(text: &str, offset: usize) -> Self {
        let mut offset = offset.min(text.len());
        while !text.is_char_boundary(offset) {
            offset -= 1;
        }
        let start = text[..offset].rfind('\n').map_or(0, |at| at + 1);
        let end = text[offset..].find('\n').map_or(text.len(), |at| offset + at);
        let line = &text[start..end];
        let info = BidiInfo::new(line, None);
        let mut cells = Vec::new();
        // A line may still hold other separators, each ending a run of its
        // own; the runs are drawn one after the other.
        for part in &info.paragraphs {
            let levels = info.reordered_levels(part, part.range.clone());
            let logical: Vec<_> = line[part.range.clone()]
                .grapheme_indices(true)
                .map(|(at, grapheme)| {
                    let at = part.range.start + at;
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
        let rtl = info.paragraphs.first().is_some_and(|part| part.level.is_rtl());
        Self { range: start..end, cells, rtl }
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
/// its `side`: over the one grapheme drawn there. At the edge of a line it
/// goes to the line read next or before. `None` when nothing in `text` is
/// drawn right to left, where moving on screen is moving in the text.
pub fn visual_step(text: &str, offset: usize, side: Affinity, right: bool) -> Option<Step> {
    if !has_rtl(text) {
        return None;
    }
    let line = Line::of(text, offset);
    let at = line.place(offset, side);
    let crossed =
        if right { line.cells.get(at) } else { at.checked_sub(1).map(|at| &line.cells[at]) };
    if let Some(cell) = crossed {
        // The caret stays beside the grapheme it went over.
        return Some(match cell.rtl == right {
            true => Step::To(cell.range.start, Affinity::After),
            false => Step::To(cell.range.end, Affinity::Before),
        });
    }
    let forward = right != line.rtl;
    Some(match forward {
        true if line.range.end < text.len() => Step::To(line.range.end + 1, Affinity::After),
        false if line.range.start > 0 => Step::To(line.range.start - 1, Affinity::Before),
        _ => Step::Leave(forward),
    })
}

/// Which end of the selected `range` Right (or Left) leaves the caret at:
/// the one drawn further that way, or for a range over several lines the
/// one read later or earlier. `None` as for [`visual_step`].
pub fn visual_collapse(text: &str, range: Range<usize>, right: bool) -> Option<(usize, Affinity)> {
    if !has_rtl(text) {
        return None;
    }
    let line = Line::of(text, range.start);
    let ends = [(range.start, Affinity::After), (range.end, Affinity::Before)];
    let last = match range.end <= line.range.end {
        true => {
            (line.place(range.end, Affinity::Before) > line.place(range.start, Affinity::After))
                == right
        }
        false => right != line.rtl,
    };
    Some(ends[usize::from(last)])
}
