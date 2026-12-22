// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rows that read right to left: their text, markers, indent and handle
//! start at the right edge. The direction comes from the text
//! (`editor_model::block_direction`), else from the interface.

use editor_model::{
    Affinity, Block, BlockId, Document, PropValue, Selection, Step, block_direction, kinds,
    visual_collapse, visual_step,
};
use ui::base::LayoutDirection;
use ui::base::text::editor_host::{BlockNode, FlowPosition, RenderContext};
use ui::component::{ActiveTheme as _, Icon, IconName, Sizable as _};
use ui::{
    AnyElement, App, Context, IntoElement as _, ParentElement as _, Styled as _, Window, div,
};

use crate::compose::Spot;
use crate::state::EditorState;

/// The space a list item's marker takes at the start of its row, the
/// space between it and the text, and a to-do's box, in rems.
const MARKER_REMS: f32 = 1.4;
const MARKER_GAP_REMS: f32 = 0.4;
const BOX_REMS: f32 = 0.95;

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

/// Whether a list item, whose marker the component library draws at the
/// left, is drawn by [`list_item`] instead.
pub(crate) fn draws_marker(block: &Block, rtl: bool) -> bool {
    rtl && matches!(block.kind.as_str(), kinds::BULLETED | kinds::NUMBERED | kinds::TODO)
}

/// A list item that starts at the right: its text, a plain leaf, with its
/// bullet, number or box to the right of the first line.
pub(crate) fn list_item(
    block: &Block,
    number: u32,
    text: AnyElement,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let rem = window.rem_size();
    let (muted, primary) = (cx.theme().muted_foreground, cx.theme().primary);
    let checked = block.props.get("checked").and_then(PropValue::as_bool).unwrap_or(false);
    let todo = block.kind.is(kinds::TODO);
    let marker = match block.kind.as_str() {
        kinds::TODO => {
            let ink = cx.theme().primary_foreground;
            let square = div()
                .size(rem * BOX_REMS)
                .flex()
                .items_center()
                .justify_center()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(if checked { primary } else { muted });
            match checked {
                true => square
                    .bg(primary)
                    .text_color(ink)
                    .child(Icon::new(IconName::Check).xsmall())
                    .into_any_element(),
                false => square.into_any_element(),
            }
        }
        // The full stop follows the number, to its left.
        kinds::NUMBERED => div().child(format!("\u{200F}{number}.")).into_any_element(),
        _ => div().child("•").into_any_element(),
    };
    let marker = div()
        .flex_none()
        .min_w(rem * MARKER_REMS)
        .h(window.line_height())
        .pl(rem * MARKER_GAP_REMS)
        .flex()
        .items_center()
        .text_color(muted)
        .child(marker);
    let text = div().flex_1().min_w_0().child(text);
    let text = if todo && checked { text.text_color(muted) } else { text };
    div().w_full().flex().flex_row().items_start().child(text).child(marker).into_any_element()
}

/// A quote that starts at the right, with its bar there.
pub(crate) fn quote(
    node: &BlockNode,
    key: u64,
    flow: FlowPosition,
    rcx: &RenderContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let style = rcx.style().clone();
    let inset = window.text_style().font_size.to_pixels(window.rem_size()) * 0.9;
    let bar = style.blockquote_style().clone().border_l_0().pl_0().border_r_2().pr(inset);
    let rcx = rcx.clone().with_style(style.with_blockquote_style(bar));
    node.render_with_id(("editor-block", key as usize), flow, &rcx, window, cx)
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
    /// A range without `extend` collapses to its end drawn that way.
    pub fn move_visually(
        &mut self,
        right: bool,
        extend: bool,
        side: Affinity,
        cx: &mut Context<Self>,
    ) -> Affinity {
        let Some((spot, head, _)) = self.head_spot() else {
            self.move_horizontally(right, extend, cx);
            return Affinity::After;
        };
        let text = self.spot_text(spot);
        if !extend && let Some(range) = self.range_in_head() {
            if let Some((to, side)) = visual_collapse(&text, range, right) {
                self.select_in(spot, to, to, cx);
                return side;
            }
        } else if let Some(step) = visual_step(&text, head, side, right) {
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
    pub(crate) fn way_out(&self, right: bool, side: Affinity, cx: &App) -> Option<bool> {
        let (Spot::Block(id), head, _) = self.head_spot()? else { return None };
        let text = self.spot_text(Spot::Block(id));
        match visual_step(&text, head, side, right) {
            Some(Step::Leave(forward)) => Some(forward),
            Some(Step::To(..)) => None,
            None if head != if right { text.len() } else { 0 } => None,
            None => Some(right != starts_right(&self.snapshot(), id, cx)),
        }
    }

    /// The selected range, when both its ends are in the head's text.
    fn range_in_head(&self) -> Option<std::ops::Range<usize>> {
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
