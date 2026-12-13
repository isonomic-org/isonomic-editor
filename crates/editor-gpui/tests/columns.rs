// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Columns in the view: a block dragged to the right edge of another
//! makes two columns drawn side by side, typing goes into a column, and
//! the bar between columns drags their widths.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, markdown, open, settle, type_text};
use editor_commands::{Side, column_shares};
use editor_gpui::EditorView;
use editor_model::{BlockId, Selection, kinds};
use ui::{
    Entity, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point,
    TestAppContext, VisualTestContext, point, px,
};

fn press(at: Point<Pixels>, cx: &mut VisualTestContext) {
    let (button, click_count) = (MouseButton::Left, 1);
    cx.simulate_event(MouseDownEvent { button, position: at, click_count, ..Default::default() });
    settle(cx);
}

fn move_to(at: Point<Pixels>, cx: &mut VisualTestContext) {
    let pressed_button = Some(MouseButton::Left);
    cx.simulate_event(MouseMoveEvent { position: at, pressed_button, ..Default::default() });
    settle(cx);
}

fn release(at: Point<Pixels>, cx: &mut VisualTestContext) {
    let (button, click_count) = (MouseButton::Left, 1);
    cx.simulate_event(MouseUpEvent { button, position: at, click_count, ..Default::default() });
    settle(cx);
}

fn row(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) -> ui::Bounds<Pixels> {
    view.read_with(cx, |view, _| view.row_bounds(id)).expect("the row was drawn")
}

fn doc(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> editor_model::Document {
    view.read_with(cx, |view, cx| view.state().read(cx).snapshot())
}

/// Drags block `moved` by its handle to the right edge of `anchor`.
fn drag_beside(
    view: &Entity<EditorView>,
    moved: BlockId,
    anchor: BlockId,
    cx: &mut VisualTestContext,
) {
    press(row(view, moved, cx).origin + point(px(8.), px(8.)), cx);
    let target = row(view, anchor, cx);
    let edge = point(target.right() - px(6.), target.center().y);
    move_to(edge, cx);
    let beside = view
        .read_with(cx, |view, cx| view.state().read(cx).block_drag().and_then(|drag| drag.beside));
    assert_eq!(beside, Some((anchor, Side::After)), "held at the edge, it would go beside");
    assert!(view.read_with(cx, |view, _| view.drop_line_bounds()).is_some(), "a line shows it");
    release(edge, cx);
}

#[ui::test]
fn a_block_dragged_to_the_edge_of_another_makes_columns_side_by_side(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "left\n\nright\n\nafter\n");
    let ids = blocks(&view, cx);
    let (left, right, after) = (ids[0], ids[1], ids[2]);
    drag_beside(&view, right, left, cx);
    let now = doc(&view, cx);
    let list = now.root()[0];
    assert_eq!(now.get(list).unwrap().kind.as_str(), kinds::COLUMN_LIST);
    assert_eq!(now.root()[1], after);

    // Side by side: the same top, the right one further right.
    let (l, r) = (row(&view, left, cx), row(&view, right, cx));
    assert!(r.origin.x > l.right() - px(1.), "{l:?} {r:?}");
    assert!((r.origin.y - l.origin.y).abs() < px(1.), "{l:?} {r:?}");
    assert!(row(&view, after, cx).origin.y >= l.bottom(), "the next block is under them");

    // Typing goes into the column the caret is in.
    let leaf = view.read_with(cx, |view, _| view.leaf_bounds(right)).unwrap();
    let end = point(leaf.right() - px(1.), leaf.center().y);
    press(end, cx);
    release(end, cx);
    keys(cx, "end");
    type_text(cx, " side");
    let now = doc(&view, cx);
    assert_eq!(now.get(right).unwrap().content.text(), "right side");
    assert_eq!(now.parent(now.parent(right).unwrap()), Some(list));
    // One undo step takes the columns away.
    keys(cx, "secondary-z secondary-z");
    assert_eq!(markdown(&view, cx), "left\n\nright\n\nafter\n");
}

#[ui::test]
fn the_bar_between_columns_drags_their_widths_in_one_step(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "left\n\nright\n");
    let ids = blocks(&view, cx);
    drag_beside(&view, ids[1], ids[0], cx);
    let list = doc(&view, cx).root()[0];
    let whole = view.read_with(cx, |view, _| view.row_bounds(list)).unwrap();
    let (l, r) = (row(&view, ids[0], cx), row(&view, ids[1], cx));
    let bar = point((l.right() + r.origin.x) / 2., l.center().y);
    press(bar, cx);
    move_to(bar + point(whole.size.width * 0.2, px(0.)), cx);
    move_to(bar + point(whole.size.width * 0.25, px(0.)), cx);
    release(bar + point(whole.size.width * 0.25, px(0.)), cx);
    let shares = column_shares(&doc(&view, cx), list);
    assert!(shares[0] > 0.65 && shares[0] < 0.85, "{shares:?}");
    assert!(row(&view, ids[0], cx).size.width > row(&view, ids[1], cx).size.width);
    keys(cx, "escape");
    view.update(cx, |view, cx| {
        view.state().update(cx, |s, cx| s.select(Selection::caret(ids[0], 0), cx))
    });
    keys(cx, "secondary-z");
    assert_eq!(column_shares(&doc(&view, cx), list), [0.5, 0.5], "one undo step");
}

#[ui::test]
fn down_from_a_column_leaves_the_columns_below_them(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "left\n\nright\n\nafter\n");
    let ids = blocks(&view, cx);
    drag_beside(&view, ids[1], ids[0], cx);
    view.update(cx, |view, cx| {
        view.state().update(cx, |s, cx| s.select(Selection::caret(ids[0], 2), cx))
    });
    settle(cx);
    keys(cx, "down");
    let head = view.read_with(cx, |view, cx| view.state().read(cx).selection().head());
    assert_eq!(head.map(|at| at.block), Some(ids[2]), "below the columns, not beside");
    keys(cx, "up");
    let head = view.read_with(cx, |view, cx| view.state().read(cx).selection().head());
    assert_eq!(head.map(|at| at.block), Some(ids[0]), "back up into the column it was in");
}
