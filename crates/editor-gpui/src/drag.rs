// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dragging blocks by their handle. A press on a handle picks the
//! block up, or the block selection it is in; moving the pointer far
//! enough drags them, a line shows where they would go, and letting go
//! there moves them as one undo step. Letting go without moving opens
//! the block menu instead, and Escape puts them down where they were.

use std::cmp::Ordering;

use editor_commands::{self as cmd, DropPlace};
use editor_model::Document;
use editor_model::{BlockId, Selection};
use ui::component::ActiveTheme as _;
use ui::{
    AnyElement, App, Bounds, Context, IntoElement as _, Pixels, Point, Styled as _, Window, canvas,
    deferred, fill, point, size,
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
        self.block_drag =
            Some(BlockDrag { handle: id, blocks, from: at, moving: false, target: None });
        cx.notify();
    }

    /// The pointer moved while blocks are picked up: they are dragged,
    /// to `target` where they can go there.
    pub fn drag_blocks_to(&mut self, target: Option<DropPlace>, cx: &mut Context<Self>) {
        let doc = self.snapshot();
        let Some(drag) = self.block_drag.as_mut() else { return };
        let selection = Selection::Blocks(drag.blocks.clone());
        let target = target.filter(|place| cmd::can_drop(&doc, &selection, *place));
        if !drag.moving || drag.target != target {
            drag.moving = true;
            drag.target = target;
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
        if let Some(place) = drag.target {
            let doc = self.snapshot();
            let count = crate::announce::blocks(drag.blocks.len());
            if self.run(cmd::move_blocks(&doc, &Selection::Blocks(drag.blocks), place), cx) {
                self.announce(format!("Moved {count}"));
            }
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
        if at.y < first.1.origin.y {
            return Some(DropPlace::Before(first.0));
        }
        if at.y >= last.1.bottom() {
            // After the last row's block, or, left of its text, after
            // the top-level block it is in.
            let mut id = last.0;
            while let Some(parent) = doc.parent(id).filter(|_| at.x < last.2) {
                id = parent;
            }
            return Some(DropPlace::After(id));
        }
        let (id, bounds, text) =
            rows.iter().find(|row| at.y >= row.1.origin.y && at.y < row.1.bottom())?;
        if at.y < bounds.center().y {
            return Some(DropPlace::Before(*id));
        }
        let shows_children = !doc.children(Some(*id)).is_empty() && !state.is_collapsed(*id);
        let further = at.x >= *text + window.rem_size() * INDENT_REMS;
        let into = DropPlace::Into(*id);
        let selection = state.block_drag().map(|drag| Selection::Blocks(drag.blocks.clone()));
        let fits = selection.is_some_and(|selection| cmd::can_drop(&doc, &selection, into));
        Some(if (shows_children || further) && fits { into } else { DropPlace::After(*id) })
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
        self.state.update(cx, |state, cx| state.drag_blocks_to(target, cx));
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
        let place = match state.block_drag().filter(|drag| drag.moving) {
            Some(drag) => drag.target?,
            None => self.custom.media.borrow().file_drop?,
        };
        let doc = state.snapshot();
        let frame = self.frame.clone();
        let color = cx.theme().primary;
        let mark = canvas(
            move |_, window, _| {
                let line = drop_line(place, &doc, &frame.borrow(), window.rem_size());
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

/// The line where blocks dropped at `place` would go: above or below a
/// row, from where its text starts, a level further in for a drop into
/// it, and across to the row's right edge.
fn drop_line(
    place: DropPlace,
    doc: &Document,
    frame: &Frame,
    rem: Pixels,
) -> Option<Bounds<Pixels>> {
    let row = |id: BlockId| frame.rows.get(&id).copied();
    let (y, left, right) = match place {
        DropPlace::Before(id) => {
            let (bounds, text) = row(id)?;
            (bounds.origin.y, text, bounds.right())
        }
        DropPlace::After(id) => {
            let (bounds, text) = row(id)?;
            // Below the last row drawn of what it holds.
            let bottom = doc
                .subtree(id)
                .into_iter()
                .filter_map(|inner| row(inner).map(|(b, _)| b.bottom()))
                .fold(bounds.bottom(), |most, bottom| if bottom > most { bottom } else { most });
            (bottom, text, bounds.right())
        }
        DropPlace::Into(id) => {
            let (bounds, text) = row(id)?;
            (bounds.bottom(), text + rem * INDENT_REMS, bounds.right())
        }
    };
    let thick = rem * DROP_LINE_REMS;
    let width = if right - left > thick { right - left } else { thick };
    Some(Bounds::new(point(left, y - thick / 2.), size(width, thick)))
}
