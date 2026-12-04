// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dragging blocks by their handle.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, markdown, open, selection, settle};
use editor_commands::DropPlace;
use editor_gpui::EditorView;
use editor_model::{BlockId, Selection};
use ui::{
    CursorStyle, Entity, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, TestAppContext, VisualTestContext, point, px,
};

fn handle_of(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) -> Point<Pixels> {
    let row = view.read_with(cx, |view, _| view.row_bounds(id)).unwrap();
    row.origin + point(px(8.), px(8.))
}

/// A point in a block's text, `down` of the way from its top, and
/// `right` past where its text starts.
fn in_row(
    view: &Entity<EditorView>,
    id: BlockId,
    down: f32,
    right: Pixels,
    cx: &mut VisualTestContext,
) -> Point<Pixels> {
    let leaf = view.read_with(cx, |view, _| view.leaf_bounds(id)).unwrap();
    point(leaf.origin.x + right, leaf.origin.y + leaf.size.height * down)
}

fn press(at: Point<Pixels>, cx: &mut VisualTestContext) {
    let button = MouseButton::Left;
    cx.simulate_event(MouseDownEvent {
        button,
        position: at,
        click_count: 1,
        ..Default::default()
    });
    settle(cx);
}

fn move_to(at: Point<Pixels>, cx: &mut VisualTestContext) {
    let pressed_button = Some(MouseButton::Left);
    cx.simulate_event(MouseMoveEvent { position: at, pressed_button, ..Default::default() });
    settle(cx);
}

fn release(at: Point<Pixels>, cx: &mut VisualTestContext) {
    let button = MouseButton::Left;
    cx.simulate_event(MouseUpEvent { button, position: at, click_count: 1, ..Default::default() });
    settle(cx);
}

fn target(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Option<DropPlace> {
    view.read_with(cx, |view, cx| view.state().read(cx).block_drag().and_then(|d| d.target))
}

fn line(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |view, _| view.drop_line_bounds()).is_some()
}

#[ui::test]
fn a_block_dragged_by_its_handle_moves_where_it_is_let_go(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "one\n\ntwo\n\nthree\n");
    let ids = blocks(&view, cx);
    let cursor = |cx: &mut VisualTestContext| view.read_with(cx, |view, _| view.pointer_cursor());

    press(handle_of(&view, ids[0], cx), cx);
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![ids[0]]), "the press selects it");
    assert!(!line(&view, cx), "no line until it moves");
    let below_three = in_row(&view, ids[2], 0.75, px(4.), cx);
    move_to(below_three, cx);
    assert_eq!(target(&view, cx), Some(DropPlace::After(ids[2])));
    assert!(line(&view, cx), "a line shows where it would go");
    assert_eq!(cursor(cx), CursorStyle::ClosedHand, "the hand closes while it drags");
    let opened = view.read_with(cx, |view, cx| view.state().read(cx).block_menu().is_some());
    assert!(!opened, "a drag opens no menu");
    release(below_three, cx);

    assert_eq!(markdown(&view, cx), "two\n\nthree\n\none\n");
    assert_eq!(blocks(&view, cx), [ids[1], ids[2], ids[0]], "the same block, moved");
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![ids[0]]));
    assert!(!line(&view, cx), "the line goes once it is let go");
    assert_eq!(cursor(cx), CursorStyle::IBeam);
    keys(cx, "secondary-z");
    assert_eq!(markdown(&view, cx), "one\n\ntwo\n\nthree\n", "one undo step");
}

#[ui::test]
fn the_top_half_drops_before_and_further_in_drops_inside(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "- one\n- two\n- three\n");
    let ids = blocks(&view, cx);
    press(handle_of(&view, ids[2], cx), cx);
    move_to(in_row(&view, ids[0], 0.25, px(4.), cx), cx);
    assert_eq!(target(&view, cx), Some(DropPlace::Before(ids[0])));
    // A level further in than its text, in the bottom half, goes inside.
    let inside = in_row(&view, ids[0], 0.75, px(48.), cx);
    move_to(inside, cx);
    assert_eq!(target(&view, cx), Some(DropPlace::Into(ids[0])));
    release(inside, cx);
    assert_eq!(markdown(&view, cx), "- one\n  - three\n- two\n");
}

#[ui::test]
fn escape_puts_the_blocks_back_and_a_selection_drags_together(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "one\n\ntwo\n\nthree\n");
    let ids = blocks(&view, cx);
    press(handle_of(&view, ids[0], cx), cx);
    move_to(in_row(&view, ids[2], 0.75, px(4.), cx), cx);
    keys(cx, "escape");
    assert!(!line(&view, cx), "Escape takes the line away");
    release(in_row(&view, ids[2], 0.75, px(4.), cx), cx);
    assert_eq!(markdown(&view, cx), "one\n\ntwo\n\nthree\n", "and nothing moves");
    let opened = view.read_with(cx, |view, cx| view.state().read(cx).block_menu().is_some());
    assert!(!opened, "nor does the menu open");

    // Two selected blocks go together, from the handle of either.
    view.update(cx, |view, cx| {
        let both = Selection::Blocks(vec![ids[0], ids[1]]);
        view.state().update(cx, |state, cx| state.select(both, cx));
    });
    settle(cx);
    press(handle_of(&view, ids[1], cx), cx);
    let below = in_row(&view, ids[2], 0.75, px(4.), cx);
    move_to(below, cx);
    release(below, cx);
    assert_eq!(markdown(&view, cx), "three\n\none\n\ntwo\n");
}

#[ui::test]
fn a_block_cannot_be_dropped_into_itself(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "- one\n  - inner\n- two\n");
    let ids = blocks(&view, cx);
    press(handle_of(&view, ids[0], cx), cx);
    let over_inner = in_row(&view, ids[1], 0.75, px(4.), cx);
    move_to(over_inner, cx);
    assert_eq!(target(&view, cx), None, "not inside what it holds");
    assert!(!line(&view, cx));
    release(over_inner, cx);
    assert_eq!(markdown(&view, cx), "- one\n  - inner\n- two\n");
    // A press and release without moving opens the menu, as before.
    let at = handle_of(&view, ids[2], cx);
    cx.simulate_click(at, Modifiers::none());
    settle(cx);
    let opened = view.read_with(cx, |view, cx| view.state().read(cx).block_menu().is_some());
    assert!(opened);
}

#[ui::test]
fn a_block_drag_held_past_the_bottom_scrolls_and_drops_there(cx: &mut TestAppContext) {
    let long: String = (0..300).map(|n| format!("paragraph {n}\n\n")).collect();
    let (view, cx) = open(cx, &long);
    let ids = blocks(&view, cx);
    let position = |id: BlockId| ids.iter().position(|each| *each == id).unwrap();
    let after = |cx: &mut VisualTestContext| match target(&view, cx) {
        Some(DropPlace::After(id) | DropPlace::Before(id) | DropPlace::Into(id)) => position(id),
        None => 0,
    };
    press(handle_of(&view, ids[0], cx), cx);
    let window = cx.update(|window, _| window.viewport_size());
    let below = point(px(40.), window.height + px(30.));
    move_to(below, cx);
    let first = after(cx);
    for _ in 0..8 {
        settle(cx);
    }
    let later = after(cx);
    assert!(later > first + 3, "the rows scroll under the drag: {first} then {later}");
    assert!(view.read_with(cx, |view, _| view.row_bounds(ids[0])).is_none(), "scrolled away");
    assert!(line(&view, cx), "the line follows to the rows now in view");

    release(below, cx);
    let moved = blocks(&view, cx);
    let now = moved.iter().position(|id| *id == ids[0]).unwrap();
    assert!(now >= first, "dropped where it was held: {now}");
    let stopped = view.read_with(cx, |view, _| view.row_bounds(moved[now]));
    settle(cx);
    settle(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.row_bounds(moved[now])),
        stopped,
        "letting go stops it"
    );
    keys(cx, "secondary-z");
    assert_eq!(blocks(&view, cx), ids, "one undo step");
}

#[ui::test]
fn a_block_drag_near_the_top_scrolls_back_up(cx: &mut TestAppContext) {
    let long: String = (0..300).map(|n| format!("paragraph {n}\n\n")).collect();
    let (view, cx) = open(cx, &long);
    let ids = blocks(&view, cx);
    keys(cx, "document-end");
    settle(cx);
    let last = *ids.last().unwrap();
    press(handle_of(&view, last, cx), cx);
    // Just inside the top edge counts, as the pointer may not leave
    // the window.
    let top = view.read_with(cx, |view, _| view.row_bounds(last)).unwrap().origin.y;
    let near_top = point(px(40.), px(2.));
    move_to(point(px(40.), top - px(40.)), cx);
    move_to(near_top, cx);
    for _ in 0..8 {
        settle(cx);
    }
    let Some(DropPlace::Before(id) | DropPlace::After(id)) = target(&view, cx) else {
        panic!("a place to drop")
    };
    let at = ids.iter().position(|each| *each == id).unwrap();
    assert!(at + 20 < ids.len(), "the rows scrolled up under the drag: {at}");
    keys(cx, "escape");
    release(near_top, cx);
    assert_eq!(blocks(&view, cx), ids, "Escape put it back");
}
