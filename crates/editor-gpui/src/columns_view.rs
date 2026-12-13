// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Columns in the view. A list of columns is one row of the index; it
//! draws each column as wide as its share, side by side, with the
//! column's blocks one under another in it, each with its own handle.
//! A bar between two columns drags their widths, one undo step a drag.

use std::collections::HashMap;

use editor_commands::{Edit, LEAST_SHARE, column_shares};
use editor_model::{BlockId, Document, PropValue, kinds};
use ui::component::ActiveTheme as _;
use ui::{
    AnyElement, App, Bounds, Context, CursorStyle, DispatchPhase, InteractiveElement as _,
    IntoElement as _, MouseButton, MouseUpEvent, ParentElement as _, Pixels, Point, Styled as _,
    Window, canvas, div, relative,
};

use crate::block_handle::handle;
use crate::rows::Rows;
use crate::view::EditorView;

/// How wide the bar between two columns is, in rems.
const BAR_REMS: f32 = 1.0;
/// The least height of an empty column, in rems.
const EMPTY_REMS: f32 = 1.5;

/// Whether `id` is a list of columns the view draws side by side.
pub(crate) fn is_column_list(doc: &Document, id: BlockId) -> bool {
    doc.get(id).is_some_and(|block| {
        block.kind.is(kinds::COLUMN_LIST) && doc.registry().is_known(&block.kind)
    })
}

/// A drag of the bar between columns `left` and `left + 1` of `list`.
#[derive(Clone, Debug)]
pub(crate) struct ColumnDrag {
    list: BlockId,
    left: usize,
    from: Pixels,
    shares: Vec<f64>,
    key: String,
}

/// What the last frame noted about columns, and a drag being held.
#[derive(Default)]
pub struct ColumnFrame {
    /// Where each list of columns was drawn.
    pub lists: HashMap<BlockId, Bounds<Pixels>>,
    pub(crate) drag: Option<ColumnDrag>,
    drags: usize,
}

/// The row of a list of columns.
pub(crate) fn column_list_row(
    rows: &Rows,
    ix: usize,
    list: BlockId,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let doc = &rows.doc;
    let Some(block) = doc.get(list) else { return div().into_any_element() };
    let key = rows.keys.borrow_mut().of(list);
    rows.drawn.borrow_mut().insert((ix, 0), (key, list));
    let shares = column_shares(doc, list);
    let columns = doc.children(Some(list)).to_vec();
    let editable = !rows.state.read(cx).is_read_only();
    let rem = window.rem_size();
    let mut slot = 1;
    let mut row = div().flex().flex_row().w_full().items_start();
    for (at, (column, share)) in columns.iter().zip(&shares).enumerate() {
        let lift = doc.depth(*column);
        let blocks: Vec<BlockId> = doc
            .subtree(*column)
            .into_iter()
            .filter(|id| id != column && !rows.state.read(cx).is_hidden(doc, *id))
            .collect();
        let mut stack = div().flex().flex_col().min_h(rem * EMPTY_REMS);
        let mut before = None;
        for (n, id) in blocks.iter().enumerate() {
            let last = n + 1 == blocks.len();
            stack = stack.child(rows.block_row((ix, slot), *id, before, last, lift, window, cx));
            (slot, before) = (slot + 1, Some(*id));
        }
        row = row.child(div().w(relative(*share as f32)).min_w_0().child(stack));
        if at + 1 < columns.len() {
            row = row.child(bar(rows, list, at, editable, rem, cx));
        }
    }
    let frame = rows.frame.clone();
    let note = canvas(
        move |bounds, _, _| {
            frame.borrow_mut().columns.lists.insert(list, bounds);
        },
        |_, _, _, _| {},
    );
    let element = div().relative().w_full().child(note.absolute().size_full()).child(row);
    let grip = match rows.state.read(cx).preset().has_block_menu() {
        true => {
            let shown = rows.menu_for == Some(list);
            handle(list, key, shown, &rows.state, &rows.focus, window, cx)
        }
        false => div().into_any_element(),
    };
    let depth = doc.depth(list).saturating_sub(1);
    let indent = rem * crate::rows::INDENT_REMS * depth as f32;
    rows.finish(block, element.into_any_element(), grip, indent, window, cx)
}

/// The bar between column `left` and the next: a line on hover, and a
/// press that starts a drag of their widths.
fn bar(
    rows: &Rows,
    list: BlockId,
    left: usize,
    editable: bool,
    rem: Pixels,
    cx: &App,
) -> AnyElement {
    let bar = div().flex_none().w(rem * BAR_REMS).self_stretch();
    if !editable {
        return bar.into_any_element();
    }
    let line = div().h_full().w(rem * 0.125).group_hover("column-bar", {
        let color = cx.theme().primary;
        move |style| style.bg(color)
    });
    let (frame, doc) = (rows.frame.clone(), rows.doc.clone());
    bar.id(("column-bar", list.0 as u64 ^ left as u64))
        .group("column-bar")
        .flex()
        .justify_center()
        .cursor(CursorStyle::ResizeLeftRight)
        .child(line)
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            cx.stop_propagation();
            window.prevent_default();
            let shares = column_shares(&doc, list);
            let mut frame = frame.borrow_mut();
            frame.columns.drags += 1;
            let key = format!("column-width-{}", frame.columns.drags);
            let from = event.position.x;
            frame.columns.drag = Some(ColumnDrag { list, left, from, shares, key });
        })
        .into_any_element()
}

/// The shares after the bar right of column `left` moved by `moved`,
/// a part of the list's width: the columns either side trade width,
/// neither going under the least share. Rounded as stored.
pub(crate) fn dragged_shares(shares: &[f64], left: usize, moved: f64) -> Vec<f64> {
    let mut out = shares.to_vec();
    let (Some(a), Some(b)) = (shares.get(left), shares.get(left + 1)) else { return out };
    let least = LEAST_SHARE.min(1.0 / shares.len().max(1) as f64);
    let pair = a + b;
    let new_a = (a + moved).clamp(least, (pair - least).max(least));
    out[left] = (new_a * 10_000.0).round() / 10_000.0;
    out[left + 1] = ((pair - new_a) * 10_000.0).round() / 10_000.0;
    out
}

impl EditorView {
    /// The pointer moved while the bar between columns is held: the
    /// widths follow, grouped into one undo step. Whether one is held.
    pub(crate) fn column_drag_move(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) -> bool {
        let (drag, bounds) = {
            let frame = self.frame.borrow();
            let Some(drag) = frame.columns.drag.clone() else { return false };
            let bounds = frame.columns.lists.get(&drag.list).copied();
            (drag, bounds)
        };
        let Some(bounds) = bounds.filter(|b| f32::from(b.size.width) > 0.0) else { return true };
        let moved = f64::from(f32::from(at.x - drag.from) / f32::from(bounds.size.width));
        let shares = dragged_shares(&drag.shares, drag.left, moved);
        self.state.update(cx, |state, cx| {
            state.apply_grouped(
                drag.list,
                &drag.key,
                |command| {
                    let doc = command.document();
                    let columns = doc.children(Some(drag.list)).to_vec();
                    if columns.len() != shares.len() {
                        return None;
                    }
                    let mut edit = Edit::new();
                    let mut changed = false;
                    for (id, share) in columns.iter().zip(&shares) {
                        let value = PropValue::Float(*share);
                        if doc.get(*id)?.props.get("width") != Some(&value) {
                            edit = edit.set_prop(*id, "width", value);
                            changed = true;
                        }
                    }
                    changed.then_some(edit)
                },
                cx,
            );
        });
        true
    }

    /// While the bar between columns is held, what hears the button
    /// come up anywhere and ends the drag.
    pub(crate) fn render_column_drag(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.frame.borrow().columns.drag.as_ref()?;
        let (view, frame) = (cx.entity(), self.frame.clone());
        let listen = canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let (view, frame) = (view.clone(), frame.clone());
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Bubble {
                        frame.borrow_mut().columns.drag = None;
                        view.update(cx, |_, cx| cx.notify());
                    }
                });
            },
        );
        Some(listen.absolute().size_0().into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::dragged_shares;

    #[test]
    fn a_bar_trades_width_between_its_two_columns_only() {
        assert_eq!(dragged_shares(&[0.5, 0.5], 0, 0.25), [0.75, 0.25]);
        assert_eq!(dragged_shares(&[0.25, 0.25, 0.5], 1, -0.1), [0.25, 0.15, 0.6]);
        // Neither side goes under the least share.
        assert_eq!(dragged_shares(&[0.5, 0.5], 0, 2.0), [0.9, 0.1]);
        assert_eq!(dragged_shares(&[0.5, 0.5], 0, -2.0), [0.1, 0.9]);
        // A bar that is not there changes nothing.
        assert_eq!(dragged_shares(&[1.0], 0, 0.3), [1.0]);
    }
}
