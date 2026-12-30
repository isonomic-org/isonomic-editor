// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Moving the selection by what is on screen: visual lines and the
//! pointer. Where a block is not drawn, movement falls back to the
//! document's own order.

use std::ops::Range;

use editor_model::{BlockId, Position, Selection, has_rtl, kinds};
use ui::base::text::editor_host::{Caret, CaretAffinity, LeafGeometry};
use ui::{
    App, Context, CursorStyle, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, Window,
    point,
};

use crate::direction::{line_ends, starts_right};
use crate::view::EditorView;

/// How far before the start of a to-do's text its checkbox reaches, in rems.
const CHECKBOX_REMS: f32 = 2.;
/// The most lines one frame scrolls while a drag holds the pointer
/// past the top or the bottom.
const MOST_LINES_A_FRAME: f32 = 6.;

impl EditorView {
    /// Moves the head to the start or end of its visual line. Without
    /// geometry for the block it moves to the block's edge.
    pub(crate) fn move_to_line_edge(&mut self, end: bool, extend: bool, cx: &mut Context<Self>) {
        let Some(head) = self.state.read(cx).head() else {
            return self.cell_line_edge(end, extend, cx);
        };
        if let Some(row) = self.head_row(cx) {
            let to = Position::new(head.block, if end { row.end } else { row.start });
            self.state.update(cx, |state, cx| state.move_head(to, extend, cx));
            return self.keep_side(end, cx);
        }
        let aim = {
            let frame = self.frame.borrow();
            let key = self.keys.borrow().get(head.block);
            key.and_then(|key| frame.leaves.get(&key)).map(|leaf| {
                let at = leaf.position_for_caret(self.head_caret(head.offset, leaf.len(), cx));
                let bounds = leaf.bounds();
                let x = if end { bounds.origin.x + bounds.size.width } else { bounds.origin.x };
                point(x, at.y + leaf.line_height() * 0.5)
            })
        };
        let found = aim.and_then(|aim| Some((self.position_at(aim, cx)?, aim)));
        let Some((to, aim)) = found.filter(|(to, _)| to.block == head.block) else {
            self.state.update(cx, |state, cx| state.move_to_edge(end, extend, cx));
            return;
        };
        self.state.update(cx, |state, cx| state.move_head(to, extend, cx));
        self.keep_aimed(aim, cx);
    }

    /// The part of its text drawn in the caret's row, for text drawn right
    /// to left, where neither end is always at the same side. `None` when
    /// it is not drawn.
    pub(crate) fn head_row(&self, cx: &App) -> Option<Range<usize>> {
        let state = self.state.read(cx);
        let (key, offset, text, rtl) = match state.selection() {
            Selection::CellText { table, cell, head, .. } => {
                let key = self.keys.borrow().get_cell(*table, *cell);
                (key, *head, state.cell_text(*table, *cell), false)
            }
            selection => {
                let head = selection.head()?;
                let key = self.keys.borrow().get(head.block);
                let rtl = starts_right(&state.snapshot(), head.block, cx);
                (key, head.offset, state.text_of(head.block), rtl)
            }
        };
        if !rtl && !has_rtl(&text) {
            return None;
        }
        let frame = self.frame.borrow();
        let leaf = frame.leaves.get(&key?)?;
        Some(line_ends(leaf, &text, self.head_caret(offset, leaf.len(), cx)))
    }

    /// Draws the caret after the character before it, or with `before`
    /// false before the one after it: at a wrap or where two directions
    /// meet these are two places.
    pub(crate) fn keep_side(&mut self, before: bool, cx: &mut Context<Self>) {
        self.upstream = before.then(|| self.state.read(cx).selection().clone());
        cx.notify();
    }

    /// After a move aimed at a point: where the head's offset has two
    /// places, at a wrap or where two directions meet, the caret is drawn
    /// at the one aimed at.
    pub(crate) fn keep_aimed(&mut self, aim: Point<Pixels>, cx: &mut Context<Self>) {
        let before = self.aimed_before(aim, cx);
        self.keep_side(before, cx);
    }

    /// Before a frame: the side a press in a cell put the caret on.
    pub(crate) fn take_press(&mut self, cx: &App) {
        let pressed = self.frame.borrow_mut().pressed_at.take();
        if let Some(at) = pressed {
            let before = self.aimed_before(at, cx);
            self.upstream = before.then(|| self.state.read(cx).selection().clone());
        }
    }

    /// Whether a point is nearer the head's place after the character
    /// before it than the one before the character after it.
    pub(crate) fn aimed_before(&self, aim: Point<Pixels>, cx: &App) -> bool {
        let state = self.state.read(cx);
        let (key, offset) = match state.selection() {
            Selection::CellText { table, cell, head, .. } => {
                (self.keys.borrow().get_cell(*table, *cell), *head)
            }
            selection => match selection.head() {
                Some(head) => (self.keys.borrow().get(head.block), head.offset),
                None => return false,
            },
        };
        let frame = self.frame.borrow();
        let Some(leaf) = key.and_then(|key| frame.leaves.get(&key)) else { return false };
        let caret = leaf.caret_for_position(aim);
        match caret.index == offset {
            true => caret.affinity == CaretAffinity::Upstream,
            // The head went elsewhere, to the end of a word say: at a wrap
            // it stays on the line aimed at.
            false => aim.y < leaf.position_for_caret(Caret::new(offset.min(leaf.len()))).y,
        }
    }

    /// Where the text of block `id` was drawn in the last frame.
    pub fn leaf_geometry(&self, id: BlockId) -> Option<LeafGeometry> {
        self.frame.borrow().leaves.get(&self.keys.borrow().get(id)?).cloned()
    }

    /// Where the caret is drawn for the head in the last frame: at a wrap,
    /// on the line End left it on.
    pub fn head_point(&self, cx: &App) -> Option<Point<Pixels>> {
        let head = self.state.read(cx).head()?;
        let frame = self.frame.borrow();
        let leaf = frame.leaves.get(&self.keys.borrow().get(head.block)?)?;
        Some(leaf.position_for_caret(self.head_caret(head.offset, leaf.len(), cx)))
    }

    /// The caret for the head at `offset` in a leaf of `len` bytes, on
    /// the line above a wrap when End put it there.
    pub(crate) fn head_caret(&self, offset: usize, len: usize, cx: &App) -> Caret {
        let offset = offset.min(len);
        match &self.upstream {
            Some(upstream) if upstream == self.state.read(cx).selection() => {
                Caret::upstream(offset)
            }
            _ => Caret::new(offset),
        }
    }

    /// Moves the head one visual line up or down, keeping its column.
    pub(crate) fn move_vertically(&mut self, down: bool, extend: bool, cx: &mut Context<Self>) {
        // A block selection steps or grows by whole blocks.
        if self.state.update(cx, |state, cx| state.step_block_selection(down, extend, cx)) {
            return;
        }
        // In and into a table, by its cells (B37).
        if !extend && self.vertically_in_table(down, cx) {
            return;
        }
        if extend && self.extend_vertically_in_table(down, cx) {
            return;
        }
        let Some(head) = self.state.read(cx).head() else { return };
        let target = {
            let frame = self.frame.borrow();
            let key = self.keys.borrow().get(head.block);
            key.and_then(|key| Some((key, frame.leaves.get(&key)?))).and_then(|(key, leaf)| {
                let at = leaf.position_for_caret(self.head_caret(head.offset, leaf.len(), cx));
                let line = leaf.line_height();
                let bounds = leaf.bounds();
                let y = if down { at.y + line * 1.5 } else { at.y - line * 0.5 };
                if y >= bounds.origin.y && y < bounds.origin.y + bounds.size.height {
                    return Some(point(at.x, y));
                }
                // Leave this block: aim at the nearest line of the
                // next drawn text leaf in that direction.
                let here = frame.order.iter().position(|(k, _)| *k == key)?;
                let mut others: Box<dyn Iterator<Item = &(u64, BlockId)>> = if down {
                    Box::new(frame.order[here + 1..].iter())
                } else {
                    Box::new(frame.order[..here].iter().rev())
                };
                // Past this leaf's lines: a leaf beside it, in another
                // column, is not the next one down or up.
                let past = |next: &&ui::base::text::editor_host::LeafGeometry| {
                    let b = next.bounds();
                    if down { b.origin.y >= bounds.bottom() } else { b.bottom() <= bounds.origin.y }
                };
                others.find_map(|(key, _)| frame.leaves.get(key).filter(past)).map(|next| {
                    let bounds = next.bounds();
                    let half = next.line_height() * 0.5;
                    let y = if down {
                        bounds.origin.y + half
                    } else {
                        bounds.origin.y + bounds.size.height - half
                    };
                    point(at.x, y)
                })
            })
        };
        match target.and_then(|target| self.position_at(target, cx)) {
            Some(to) => {
                self.state.update(cx, |state, cx| state.move_head(to, extend, cx));
                if let Some(aim) = target {
                    self.keep_aimed(aim, cx);
                }
            }
            // Nothing drawn that way, or the head itself is out of
            // view: step to the neighbouring block instead.
            None => self.state.update(cx, |state, cx| state.move_by_block(down, extend, cx)),
        }
    }

    /// A to-do whose checkbox, which sits just before the start of its text, is
    /// under the point.
    fn checkbox_at(
        &self,
        at: Point<Pixels>,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<BlockId> {
        let frame = self.frame.borrow();
        let doc = self.state.read(cx).snapshot();
        let reach = window.rem_size() * CHECKBOX_REMS;
        frame.order.iter().find_map(|(key, id)| {
            let leaf = frame.leaves.get(key)?;
            let bounds = leaf.bounds();
            let beside = match frame.from_right.contains(id) {
                true => at.x > bounds.right() && at.x <= bounds.right() + reach,
                false => at.x < bounds.origin.x && at.x >= bounds.origin.x - reach,
            };
            let level = at.y >= bounds.origin.y && at.y < bounds.origin.y + leaf.line_height();
            let todo = doc.get(*id).is_some_and(|block| block.kind.is(kinds::TODO));
            (beside && level && todo).then_some(*id)
        })
    }

    pub(crate) fn mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        if let Some(id) = self.checkbox_at(event.position, window, cx) {
            return self.state.update(cx, |state, cx| state.toggle_todo(id, cx));
        }
        if self.open_mention_at(event.position, cx) {
            return;
        }
        let Some(to) = self.position_at(event.position, cx) else { return };
        // The command modifier with a click opens a link, which the
        // row's own link handler does; the caret stays where it was.
        if event.modifiers.secondary(cx) && self.state.read(cx).link_at(to).is_some() {
            return;
        }
        let extend = event.modifiers.shift;
        self.state.update(cx, |state, cx| match event.click_count {
            2 => state.select_word_at(to, cx),
            3 => state.select_block_at(to, cx),
            _ => state.move_head(to, extend, cx),
        });
        // Where one offset has two places the caret stays at the one
        // clicked; a click places it afresh, even on the same offset.
        self.keep_aimed(event.position, cx);
        // A second or third click selects a word or a block, and a
        // drag after it would only undo that.
        self.dragging = event.click_count == 1;
    }

    /// The cursor over the text: the I-beam, the pointing hand on a
    /// to-do's box, which a press ticks, and the closed hand while
    /// blocks are dragged by a handle.
    pub fn pointer_cursor(&self) -> CursorStyle {
        if self.grabbing {
            CursorStyle::ClosedHand
        } else if self.over_checkbox && !self.dragging {
            CursorStyle::PointingHand
        } else {
            CursorStyle::IBeam
        }
    }

    pub(crate) fn mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.table_drag_move(event.position, window, cx) {
            return;
        }
        if self.column_drag_move(event.position, cx) {
            return;
        }
        if event.pressed_button == Some(MouseButton::Left)
            && self.drag_blocks(event.position, window, cx)
        {
            return;
        }
        if self.drag_out(event.position, window, cx) {
            return;
        }
        self.table_hover(event.position, window, cx);
        // A drag from a cell (B37).
        if event.pressed_button == Some(MouseButton::Left)
            && self.drag_from_cell(event.position, window, cx)
        {
            return self.note_past_edge(event.position, cx);
        }
        let over = !self.dragging && self.checkbox_at(event.position, window, cx).is_some();
        if over != self.over_checkbox {
            self.over_checkbox = over;
            cx.notify();
        }
        if !self.dragging || event.pressed_button != Some(MouseButton::Left) {
            return self.end_drag();
        }
        if self.drag_text_over_table(event.position, window, cx) {
            // A table the text drag reached is taken whole.
        } else if let Some(to) = self.position_at(event.position, cx) {
            self.state.update(cx, |state, cx| state.move_head(to, true, cx));
        }
        self.note_past_edge(event.position, cx);
    }

    /// Notes whether a drag holds the pointer above or below the rows,
    /// which scrolls each frame.
    fn note_past_edge(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let view = self.list.viewport_bounds();
        let past = at.y < view.origin.y || at.y > view.origin.y + view.size.height;
        self.drag_past = past.then_some(at);
        if past {
            cx.notify();
        }
    }

    pub(crate) fn end_drag(&mut self) {
        self.dragging = false;
        self.drag_past = None;
        self.frame.borrow_mut().cell_press = None;
    }

    /// While a drag holds the pointer above or below the rows, scrolls
    /// that way, further the further out the pointer is, and extends
    /// the selection to the text now under it, or, for dragged blocks,
    /// moves where they would go to the row now at the edge. Called
    /// once a frame.
    pub(crate) fn drag_past_edge(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.drag_past else { return };
        let blocks = self.state.read(cx).block_drag().is_some_and(|drag| drag.moving);
        // Nothing to drag or nothing to scroll: a compact editor as tall
        // as its text has no rows past its edges.
        let nothing_hidden = self.list.max_offset_for_scrollbar().y <= ui::px(0.);
        let from_cell = self.frame.borrow().cell_press.is_some();
        if (!blocks && !self.dragging && !from_cell) || nothing_hidden {
            self.drag_past = None;
            return;
        }
        let view = self.list.viewport_bounds();
        let (top, bottom) = (view.origin.y, view.origin.y + view.size.height);
        let line = window.line_height();
        let most = line * MOST_LINES_A_FRAME;
        let by = if at.y < top {
            (at.y - top - line).max(-most)
        } else if at.y > bottom {
            (at.y - bottom + line).min(most)
        } else {
            self.drag_past = None;
            return;
        };
        // The text under the pointer as of the last frame, which drew
        // what the step before this one scrolled to.
        let edge = point(at.x, at.y.clamp(top + line * 0.5, bottom - line * 0.5));
        if blocks {
            // Dragged blocks would go where the row now at the edge is.
            let target = self.drop_place_at(edge, window, cx);
            self.state.update(cx, |state, cx| state.drag_blocks_to(target, cx));
        } else if self.drag_from_cell(edge, window, cx)
            || self.drag_text_over_table(edge, window, cx)
        {
            // The cells, or the table, under the pointer at the edge.
        } else if let Some(to) = self.position_at(edge, cx) {
            self.state.update(cx, |state, cx| state.move_head(to, true, cx));
        }
        self.list.scroll_by(by);
        window.request_animation_frame();
    }
}
