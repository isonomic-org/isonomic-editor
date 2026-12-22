// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dragging blocks by their handle. A press on a handle picks the
//! block up, or the block selection it is in; moving the pointer far
//! enough drags them, a line shows where they would go, and letting go
//! there moves them as one undo step. Letting go without moving opens
//! the block menu instead, and Escape puts them down where they were.

use std::cmp::Ordering;

use editor_commands::{self as cmd, DropPlace, Side};
use editor_model::Document;
use editor_model::{BlockId, Selection};
use ui::component::ActiveTheme as _;
use ui::{
    AnyElement, App, Bounds, Context, IntoElement as _, Pixels, Point, Styled as _, Window, canvas,
    deferred, fill, point, px, size,
};

use crate::rows::INDENT_REMS;
use crate::state::EditorState;
use crate::surface::Frame;
use crate::view::EditorView;

/// How far the pointer moves, in rems, before a press on a handle
/// becomes a drag.
const DRAG_START_REMS: f32 = 0.25;
/// How thick the line that shows where dragged blocks go is, in rems.
const DROP_LINE_REMS: f32 = 0.125;
/// The part of a row's width at its right edge where dragged blocks go
/// beside it.
const BESIDE_EDGE: f32 = 0.15;

/// Blocks picked up by a handle.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockDrag {
    /// The block whose handle was pressed.
    pub handle: BlockId,
    /// What moves: that block, or the block selection it was in.
    pub blocks: Vec<BlockId>,
    /// Where the press was.
    pub from: Point<Pixels>,
    /// Whether the pointer has moved far enough to be a drag.
    pub moving: bool,
    /// Where they would go if let go now; `None` where they cannot.
    pub target: Option<DropPlace>,
    /// Or the block they would go beside, in a new column on that side
    /// of it, when held at the edge of its row.
    pub beside: Option<(BlockId, Side)>,
}

impl EditorState {
    pub fn block_drag(&self) -> Option<&BlockDrag> {
        self.block_drag.as_ref()
    }

    /// A press on a block's handle: selects the block, or keeps the
    /// block selection it is in, and picks it up.
    pub fn press_handle(&mut self, id: BlockId, at: Point<Pixels>, cx: &mut Context<Self>) {
        if !self.snapshot().contains(id) || !self.preset().has_block_menu() {
            return;
        }
        self.close_menu(cx);
        self.close_block_menu(cx);
        let blocks = match &self.selection {
            Selection::Blocks(blocks) if blocks.contains(&id) => blocks.clone(),
            _ => vec![id],
        };
        self.select(Selection::Blocks(blocks.clone()), cx);
        self.block_drag = Some(BlockDrag {
            handle: id,
            blocks,
            from: at,
            moving: false,
            target: None,
            beside: None,
        });
        cx.notify();
    }

    /// The pointer moved while blocks are picked up: they are dragged,
    /// to `target` where they can go there.
    pub fn drag_blocks_to(&mut self, target: Option<DropPlace>, cx: &mut Context<Self>) {
        self.drag_blocks_toward(target, None, cx);
    }

    /// As [`EditorState::drag_blocks_to`], or beside a block, in a new
    /// column on that side of it, where they can go there.
    pub fn drag_blocks_toward(
        &mut self,
        target: Option<DropPlace>,
        beside: Option<(BlockId, Side)>,
        cx: &mut Context<Self>,
    ) {
        let doc = self.snapshot();
        let Some(drag) = self.block_drag.as_mut() else { return };
        let selection = Selection::Blocks(drag.blocks.clone());
        let beside = beside.filter(|(anchor, _)| cmd::can_place_beside(&doc, &selection, *anchor));
        let target =
            target.filter(|place| beside.is_none() && cmd::can_drop(&doc, &selection, *place));
        if !drag.moving || drag.target != target || drag.beside != beside {
            drag.moving = true;
            drag.target = target;
            drag.beside = beside;
            cx.notify();
        }
    }

    /// Lets go of picked-up blocks. Dragged, they move to where they
    /// were dragged; only pressed, the handle's block menu opens.
    /// `true` when blocks were picked up.
    pub fn release_handle(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(drag) = self.block_drag.take() else { return false };
        cx.notify();
        if !drag.moving {
            self.open_block_menu(drag.handle, drag.from, cx);
            return true;
        }
        let doc = self.snapshot();
        let count = crate::announce::blocks(drag.blocks.len());
        let selection = Selection::Blocks(drag.blocks);
        let moved = if let Some((anchor, side)) = drag.beside {
            let tx = cmd::move_beside(&doc, &selection, anchor, side, self.store.ids());
            self.run(tx, cx)
        } else if let Some(place) = drag.target {
            self.run(cmd::move_blocks(&doc, &selection, place), cx)
        } else {
            false
        };
        if moved {
            self.announce(format!("Moved {count}"));
        }
        true
    }

    /// Puts picked-up blocks down where they were. `true` when there
    /// were any.
    pub fn cancel_block_drag(&mut self, cx: &mut Context<Self>) -> bool {
        let dropped = self.block_drag.take().is_some();
        if dropped {
            cx.notify();
        }
        dropped
    }
}

impl EditorView {
    /// Where blocks dragged to a point would go: before the row under
    /// it in its top half; in its bottom half after it, or into it as
    /// the first child when it shows children or the pointer is a level
    /// further in than its text.
    pub fn drop_place_at(&self, at: Point<Pixels>, window: &Window, cx: &App) -> Option<DropPlace> {
        let state = self.state.read(cx);
        let doc = state.snapshot();
        let frame = self.frame.borrow();
        let mut rows: Vec<(BlockId, Bounds<Pixels>, Pixels)> =
            frame.rows.iter().map(|(id, (bounds, text))| (*id, *bounds, *text)).collect();
        rows.sort_by(|a, b| a.1.origin.y.partial_cmp(&b.1.origin.y).unwrap_or(Ordering::Equal));
        let (first, last) = (rows.first()?, rows.last()?);
        // How far in from the start of a row's text the pointer is. The
        // start is taken on the side the drag's handle is on, whichever
        // way the row reads: a drag straight down is no further in.
        let picked = self.picked_at_right(&doc, cx);
        let depth = |(id, bounds, text): &(BlockId, Bounds<Pixels>, Pixels)| {
            let right = frame.from_right.contains(id);
            let inset = if right { bounds.right() - *text } else { *text - bounds.origin.x };
            match picked.unwrap_or(right) {
                true => bounds.right() - inset - at.x,
                false => at.x - bounds.origin.x - inset,
            }
        };
        if at.y < first.1.origin.y {
            return Some(DropPlace::Before(first.0));
        }
        if at.y >= last.1.bottom() {
            // After the last row's block, or, before the start of its
            // text, after the top-level block it is in.
            let mut id = last.0;
            let outside = depth(last) < px(0.);
            while let Some(parent) = doc.parent(id).filter(|_| outside) {
                id = parent;
            }
            return Some(DropPlace::After(id));
        }
        // Rows side by side, in columns, share heights: the one the
        // pointer is in, the innermost, is taken first.
        let within = |row: &&(BlockId, Bounds<Pixels>, Pixels)| row.1.contains(&at);
        let area = |row: &&(BlockId, Bounds<Pixels>, Pixels)| {
            f32::from(row.1.size.width) * f32::from(row.1.size.height)
        };
        let inner = rows
            .iter()
            .filter(within)
            .min_by(|a, b| area(a).partial_cmp(&area(b)).unwrap_or(Ordering::Equal));
        let (id, bounds, text) = inner
            .or_else(|| rows.iter().find(|row| at.y >= row.1.origin.y && at.y < row.1.bottom()))?;
        if at.y < bounds.center().y {
            return Some(DropPlace::Before(*id));
        }
        let shows_children = !doc.children(Some(*id)).is_empty() && !state.is_collapsed(*id);
        let further = depth(&(*id, *bounds, *text)) >= window.rem_size() * INDENT_REMS;
        let into = DropPlace::Into(*id);
        let selection = state.block_drag().map(|drag| Selection::Blocks(drag.blocks.clone()));
        let fits = selection.is_some_and(|selection| cmd::can_drop(&doc, &selection, into));
        Some(if (shows_children || further) && fits { into } else { DropPlace::After(*id) })
    }

    /// Whether the blocks being dragged were picked up by a handle at the
    /// right. `None` when none are.
    fn picked_at_right(&self, doc: &Document, cx: &App) -> Option<bool> {
        let first = *self.state.read(cx).block_drag()?.blocks.first()?;
        Some(crate::direction::starts_right(doc, first, cx))
    }

    /// The block whose row the pointer is at the right edge of, past
    /// its text: dragged blocks held there go beside it, in a new
    /// column to its right. Blocks picked up by a handle at the right,
    /// as text that reads right to left has, go beside at the left edge
    /// instead, away from where the drag starts. Not a list of columns
    /// itself.
    pub fn beside_at(
        &self,
        at: Point<Pixels>,
        window: &Window,
        cx: &App,
    ) -> Option<(BlockId, Side)> {
        let doc = self.state.read(cx).snapshot();
        let frame = self.frame.borrow();
        let (id, bounds) = frame
            .rows
            .iter()
            .filter(|(_, (bounds, _))| bounds.contains(&at))
            .min_by(|a, b| {
                let area = |b: &Bounds<Pixels>| f32::from(b.size.width) * f32::from(b.size.height);
                area(&a.1.0).partial_cmp(&area(&b.1.0)).unwrap_or(Ordering::Equal)
            })
            .map(|(id, (bounds, _))| (*id, *bounds))?;
        if crate::columns_view::is_column_list(&doc, id) {
            return None;
        }
        let edge = (bounds.size.width * BESIDE_EDGE).max(window.rem_size() * 3.);
        match self.picked_at_right(&doc, cx).unwrap_or(false) {
            true => (at.x <= bounds.origin.x + edge).then_some((id, Side::Before)),
            false => (at.x >= bounds.right() - edge).then_some((id, Side::After)),
        }
    }

    /// While blocks are picked up, a move of the pointer with the
    /// button held. `false` when none are.
    pub(crate) fn drag_blocks(
        &mut self,
        at: Point<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(drag) = self.state.read(cx).block_drag().cloned() else { return false };
        let reach = window.rem_size() * DRAG_START_REMS;
        let moved = (at.x - drag.from.x).abs().max((at.y - drag.from.y).abs());
        if !drag.moving && moved < reach {
            return true;
        }
        let target = self.drop_place_at(at, window, cx);
        let beside = self.beside_at(at, window, cx);
        self.state.update(cx, |state, cx| state.drag_blocks_toward(target, beside, cx));
        // Held past the top or the bottom, the rows scroll each frame.
        let view = self.list.viewport_bounds();
        let past = at.y < view.origin.y || at.y > view.origin.y + view.size.height;
        self.drag_past = past.then_some(at);
        if past {
            cx.notify();
        }
        if !self.grabbing {
            self.grabbing = true;
            cx.notify();
        }
        true
    }

    /// The button came up: lets go of any blocks picked up.
    pub(crate) fn release_blocks(&mut self, cx: &mut Context<Self>) {
        self.grabbing = false;
        self.drag_past = None;
        self.state.update(cx, |state, cx| state.release_handle(cx));
    }

    /// Where the line that shows where dragged blocks would go was
    /// drawn in the last frame.
    pub fn drop_line_bounds(&self) -> Option<Bounds<Pixels>> {
        self.frame.borrow().drop_line
    }

    /// Where the rows were laid out in the last frame: the whole editor
    /// for most presets, as tall as its text for Compact.
    pub fn rows_bounds(&self) -> Bounds<Pixels> {
        self.list.viewport_bounds()
    }

    /// Where a block's row, its handle's space included, was drawn in
    /// the last frame.
    pub fn row_bounds(&self, id: BlockId) -> Option<Bounds<Pixels>> {
        self.frame.borrow().rows.get(&id).map(|(bounds, _)| *bounds)
    }

    /// Where a block's row was drawn in the last frame, and where in it
    /// what the row shows starts, past its handle and indent.
    pub fn row_start(&self, id: BlockId) -> Option<(Bounds<Pixels>, Pixels)> {
        self.frame.borrow().rows.get(&id).copied()
    }

    /// The line where dragged blocks, or files dragged in from outside,
    /// would go. It is worked out once the rows are laid out, so it is
    /// drawn over them, deferred.
    pub(crate) fn render_drop_line(&self, cx: &App) -> Option<AnyElement> {
        self.frame.borrow_mut().drop_line = None;
        let state = self.state.read(cx);
        // Files that left the window, or were let go, show nothing.
        if !cx.has_active_drag() {
            self.custom.media.borrow_mut().file_drop = None;
        }
        let moving = state.block_drag().filter(|drag| drag.moving);
        let beside = moving.and_then(|drag| drag.beside);
        let place = match moving {
            Some(drag) => drag.target.or(beside.map(|(id, _)| DropPlace::After(id)))?,
            None => self.custom.media.borrow().file_drop?,
        };
        let doc = state.snapshot();
        let frame = self.frame.clone();
        let color = cx.theme().primary;
        let mark = canvas(
            move |_, window, _| {
                let (frame_now, rem) = (frame.borrow(), window.rem_size());
                let line = match beside {
                    Some((id, side)) => beside_line(id, side, &frame_now, rem),
                    None => drop_line(place, &doc, &frame_now, rem),
                };
                drop(frame_now);
                frame.borrow_mut().drop_line = line;
                line
            },
            move |_, line, window, _| {
                if let Some(line) = line {
                    window.paint_quad(fill(line, color));
                }
            },
        );
        Some(deferred(mark.absolute().size_full()).into_any_element())
    }
}

/// The upright line at the edge of a row that shows dragged blocks
/// would go beside it, on that `side`.
fn beside_line(id: BlockId, side: Side, frame: &Frame, rem: Pixels) -> Option<Bounds<Pixels>> {
    let (bounds, _) = frame.rows.get(&id).copied()?;
    let thick = rem * DROP_LINE_REMS;
    let x = match side {
        Side::Before => bounds.origin.x,
        _ => bounds.right() - thick,
    };
    let origin = point(x, bounds.origin.y);
    Some(Bounds::new(origin, size(thick, bounds.size.height)))
}

/// The line where blocks dropped at `place` would go: above or below a
/// row, from where its text starts, a level further in for a drop into
/// it, and across to the row's other edge.
fn drop_line(
    place: DropPlace,
    doc: &Document,
    frame: &Frame,
    rem: Pixels,
) -> Option<Bounds<Pixels>> {
    let row = |id: BlockId| frame.rows.get(&id).copied();
    let (y, text, id, bounds) = match place {
        DropPlace::Before(id) => {
            let (bounds, text) = row(id)?;
            (bounds.origin.y, text, id, bounds)
        }
        DropPlace::After(id) => {
            let (bounds, text) = row(id)?;
            // Below the last row drawn of what it holds.
            let bottom = doc
                .subtree(id)
                .into_iter()
                .filter_map(|inner| row(inner).map(|(b, _)| b.bottom()))
                .fold(bounds.bottom(), |most, bottom| if bottom > most { bottom } else { most });
            (bottom, text, id, bounds)
        }
        DropPlace::Into(id) => {
            let (bounds, text) = row(id)?;
            let step = rem * INDENT_REMS;
            let text = if frame.from_right.contains(&id) { text - step } else { text + step };
            (bounds.bottom(), text, id, bounds)
        }
    };
    let (left, right) = match frame.from_right.contains(&id) {
        true => (bounds.origin.x, text),
        false => (text, bounds.right()),
    };
    let thick = rem * DROP_LINE_REMS;
    let width = if right - left > thick { right - left } else { thick };
    Some(Bounds::new(point(left, y - thick / 2.), size(width, thick)))
}
