// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rows that read right to left: their text, markers, indent and handle
//! start at the right edge. The direction comes from the text
//! (`editor_model::block_direction`), else from the interface.

use std::ops::Range;

use editor_model::{
    Affinity, BlockId, Direction, Document, Reading, Selection, Step, base_direction,
    block_direction, visual_collapse, visual_step,
};
use ui::base::LayoutDirection;
use ui::base::text::editor_host::{Caret, LeafGeometry};
use ui::{App, Context, Styled as _, div};
use unicode_segmentation::UnicodeSegmentation as _;

use crate::compose::Spot;
use crate::state::EditorState;

/// Whether the row of `id` starts at the right. Blocks without formatted
/// text (code, tables, media, dividers) always start at the left.
pub(crate) fn starts_right(doc: &Document, id: BlockId, cx: &App) -> bool {
    let formatted = doc.get(id).is_some_and(crate::block_tunes::aligns);
    formatted
        && match block_direction(doc, id) {
            Some(direction) => direction.is_rtl(),
            None => LayoutDirection::global(cx).is_rtl(),
        }
}

/// The component library's name for a direction.
pub(crate) fn layout_direction(rtl: bool) -> LayoutDirection {
    if rtl { LayoutDirection::Rtl } else { LayoutDirection::Ltr }
}

/// Where the drawn line that holds `caret` starts and ends in `text`, the
/// text of `leaf`, in the order it is read. Rows are cut in that order, so
/// the ends are found by the height each offset is drawn at.
pub(crate) fn line_ends(leaf: &LeafGeometry, text: &str, caret: Caret) -> Range<usize> {
    let mut at = caret.index.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    let first = text[..at].rfind('\n').map_or(0, |found| found + 1);
    let last = text[at..].find('\n').map_or(text.len(), |found| at + found);
    let half = leaf.line_height() * 0.5;
    let row = leaf.position_for_caret(caret).y;
    let offsets: Vec<usize> = text[first..last]
        .grapheme_indices(true)
        .map(|(offset, _)| first + offset)
        .chain([last])
        .collect();
    let above =
        offsets.partition_point(|at| leaf.position_for_caret(Caret::new(*at)).y < row - half);
    let through =
        offsets.partition_point(|at| leaf.position_for_caret(Caret::upstream(*at)).y < row + half);
    let start = offsets.get(above).copied().unwrap_or(first);
    let end = through.checked_sub(1).and_then(|place| offsets.get(place)).copied().unwrap_or(last);
    start.min(at)..end.max(at)
}

/// `element` as a row that runs from the right when `rtl`.
pub(crate) fn row_from(rtl: bool) -> ui::Div {
    let row = div().flex();
    if rtl { row.flex_row_reverse() } else { row.flex_row() }
}

impl EditorState {
    /// Moves the head over the one character drawn to its right, or with
    /// `right` false its left, whichever way the text there reads; at the
    /// edge of a block's text, to the block read next or before. `side` is
    /// the side of its offset the caret is on, and the answer the side it
    /// comes to: where two directions meet, one offset has two places.
    /// A range without `extend` collapses to its end drawn that way. `row`
    /// is the part of the text in the caret's drawn row, where that is
    /// known; the whole line otherwise.
    pub fn move_visually(
        &mut self,
        right: bool,
        extend: bool,
        side: Affinity,
        row: Option<Range<usize>>,
        cx: &mut Context<Self>,
    ) -> Affinity {
        let Some((spot, head, _)) = self.head_spot() else {
            self.move_horizontally(right, extend, cx);
            return Affinity::After;
        };
        let text = self.spot_text(spot);
        let reading = self.reading(spot, &text, row, cx);
        if !extend && let Some(range) = self.range_in_head() {
            if let Some((to, side)) = visual_collapse(&text, range, right, &reading) {
                self.select_in(spot, to, to, cx);
                return side;
            }
        } else if let Some(step) = visual_step(&text, head, side, right, &reading) {
            match step {
                Step::To(to, side) => {
                    self.head_to(spot, to, extend, cx);
                    return side;
                }
                Step::Leave(forward) => {
                    self.leave_text(spot, right, forward, extend, cx);
                    return Affinity::After;
                }
            }
        } else if let Spot::Block(id) = spot
            && head == if right { text.len() } else { 0 }
            && starts_right(&self.snapshot(), id, cx)
        {
            // An empty block, or one of digits, that reads right to left
            // as the text before it: it is left the way that text is.
            self.leave_text(spot, right, !right, extend, cx);
            return Affinity::After;
        }
        self.move_horizontally(right, extend, cx);
        Affinity::After
    }

    /// Whether Right, or with `right` false Left, takes the head out of its
    /// block's text, and if so whether to what is read next.
    pub(crate) fn way_out(
        &self,
        right: bool,
        side: Affinity,
        row: Option<Range<usize>>,
        cx: &App,
    ) -> Option<bool> {
        let (Spot::Block(id), head, _) = self.head_spot()? else { return None };
        let text = self.spot_text(Spot::Block(id));
        let reading = self.reading(Spot::Block(id), &text, row, cx);
        match visual_step(&text, head, side, right, &reading) {
            Some(Step::Leave(forward)) => Some(forward),
            Some(Step::To(..)) => None,
            None if head != if right { text.len() } else { 0 } => None,
            None => Some(right != starts_right(&self.snapshot(), id, cx)),
        }
    }

    /// How the text of `spot` is drawn: from the side its block starts at,
    /// where the build sets text in the direction it is given, else each
    /// line by its own first letter.
    fn reading(&self, spot: Spot, text: &str, row: Option<Range<usize>>, cx: &App) -> Reading {
        let given = cfg!(all(feature = "bidi-direction", not(feature = "fast")));
        let base = match spot {
            _ if !given => None,
            Spot::Cell(..) => base_direction(text),
            Spot::Block(id) => {
                let doc = self.snapshot();
                let formatted = doc.get(id).is_some_and(crate::block_tunes::aligns);
                let rtl = formatted.then(|| starts_right(&doc, id, cx));
                rtl.map(|rtl| if rtl { Direction::Rtl } else { Direction::Ltr })
            }
        };
        Reading { base, row }
    }

    /// The selected range, when both its ends are in the head's text.
    fn range_in_head(&self) -> Option<Range<usize>> {
        let (anchor, head) = match &self.selection {
            Selection::Text { anchor, head } if anchor.block == head.block => {
                (anchor.offset, head.offset)
            }
            Selection::CellText { anchor, head, .. } => (*anchor, *head),
            _ => return None,
        };
        (anchor != head).then(|| anchor.min(head)..anchor.max(head))
    }

    /// Moves the head within its own text.
    fn head_to(&mut self, spot: Spot, to: usize, extend: bool, cx: &mut Context<Self>) {
        match spot {
            Spot::Block(id) => self.move_head(editor_model::Position::new(id, to), extend, cx),
            Spot::Cell(..) if extend => self.extend_in_cell(to, cx),
            Spot::Cell(..) => self.select_in(spot, to, to, cx),
        }
    }
}
