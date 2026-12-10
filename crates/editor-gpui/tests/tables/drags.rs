// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dragging rows and columns by their grips, and column borders (B39):
//! the drop line, Escape, scrolling at the edges, and one undo step a
//! drag.

use editor_gpui::{EditorState, EditorView, TableChrome};
use editor_model::Selection;
use ui::{
    Bounds, Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext,
    point, px,
};

use crate::common::{keys, settle};
use crate::support::*;

fn chrome(
    view: &Entity<EditorView>,
    cx: &mut VisualTestContext,
    piece: TableChrome,
) -> Bounds<Pixels> {
    let found = view.read_with(cx, |view, _| view.table_chrome_bounds(TABLE, piece));
    found.unwrap_or_else(|| panic!("{piece:?} is drawn"))
}

fn cell(view: &Entity<EditorView>, cx: &mut VisualTestContext, r: u128, c: u128) -> Bounds<Pixels> {
    view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(r, c))).expect("the cell is drawn")
}

fn down(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    settle(cx);
}

fn held(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, Some(MouseButton::Left), Modifiers::none());
    settle(cx);
}

fn up(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    settle(cx);
}

fn hover(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None::<MouseButton>, Modifiers::none());
    settle(cx);
}

fn rows(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<u128> {
    table_of(view, cx).rows().iter().map(|r| r.0 - row(0).0).collect()
}

fn columns(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<u128> {
    table_of(view, cx).columns().iter().map(|c| c.id.0 - col(0).0).collect()
}

fn width(view: &Entity<EditorView>, cx: &mut VisualTestContext, c: u128) -> Option<f64> {
    table_of(view, cx).column(col(c)).and_then(|column| column.width)
}

fn undo(view: &Entity<EditorView>, cx: &mut VisualTestContext) {
    edit(view, cx, |s, cx| s.undo(cx));
}

fn menu_open(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |view, cx| view.state().read(cx).block_menu().is_some())
}

#[ui::test]
fn a_row_dragged_by_its_grip_lands_where_the_line_shows(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(4, 2, false)));
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(1, 0), 0), cx));
    let grip = chrome(&view, cx, TableChrome::RowGrip(row(1))).center();
    down(cx, grip);
    assert!(view.read_with(cx, |view, _| view.table_drop_line()).is_none(), "not moved yet");
    let below = cell(&view, cx, 2, 1).bottom() + px(2.);
    held(cx, point(grip.x, below));
    let line = view.read_with(cx, |view, _| view.table_drop_line()).expect("a drop line");
    assert!((line.center().y - cell(&view, cx, 3, 0).top()).abs() < px(12.), "{line:?}");
    up(cx, point(grip.x, below));
    assert_eq!(rows(&view, cx), vec![0, 2, 1, 3]);
    assert!(!menu_open(&view, cx), "a drag opens no menu");
    assert!(view.read_with(cx, |view, _| view.table_drop_line()).is_none());
    undo(&view, cx);
    assert_eq!(rows(&view, cx), vec![0, 1, 2, 3], "one undo step");
}

#[ui::test]
fn selected_rows_move_together_and_past_the_last_row(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(4, 2, false)));
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(0, 0), 0), cx));
    let first = chrome(&view, cx, TableChrome::RowGrip(row(0))).center();
    cx.simulate_click(first, Modifiers::none());
    settle(cx);
    edit(&view, cx, |s, cx| s.close_block_menu(cx));
    let middle = cell(&view, cx, 1, 1).center();
    hover(cx, middle);
    let second = chrome(&view, cx, TableChrome::RowGrip(row(1))).center();
    cx.simulate_mouse_down(second, MouseButton::Left, Modifiers::shift());
    settle(cx);
    let past = cell(&view, cx, 3, 0).bottom() + px(40.);
    held(cx, point(second.x, past));
    up(cx, point(second.x, past));
    assert_eq!(rows(&view, cx), vec![2, 3, 0, 1]);
}

#[ui::test]
fn escape_puts_dragged_rows_back(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 2, false)));
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(0, 0), 0), cx));
    let could = can_undo(&view, cx);
    let grip = chrome(&view, cx, TableChrome::RowGrip(row(0))).center();
    down(cx, grip);
    let below = cell(&view, cx, 2, 0).bottom();
    held(cx, point(grip.x, below));
    keys(cx, "escape");
    assert!(view.read_with(cx, |view, _| view.table_drop_line()).is_none());
    up(cx, point(grip.x, below));
    assert_eq!(rows(&view, cx), vec![0, 1, 2]);
    assert_eq!(can_undo(&view, cx), could, "no step made");
}

#[ui::test]
fn a_press_that_hardly_moves_opens_the_menu(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 2, false)));
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(1, 0), 0), cx));
    let grip = chrome(&view, cx, TableChrome::RowGrip(row(1))).center();
    down(cx, grip);
    held(cx, point(grip.x, grip.y + px(1.)));
    up(cx, point(grip.x, grip.y + px(1.)));
    assert!(menu_open(&view, cx));
    assert_eq!(rows(&view, cx), vec![0, 1, 2]);
}

#[ui::test]
fn a_column_dragged_by_its_grip_moves_in_one_step(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(2, 3, false)));
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(0, 0), 0), cx));
    let grip = chrome(&view, cx, TableChrome::ColumnGrip(col(0))).center();
    down(cx, grip);
    let right = cell(&view, cx, 0, 2).right() + px(4.);
    held(cx, point(right, grip.y));
    assert!(view.read_with(cx, |view, _| view.table_drop_line()).is_some());
    up(cx, point(right, grip.y));
    assert_eq!(columns(&view, cx), vec![1, 2, 0]);
    undo(&view, cx);
    assert_eq!(columns(&view, cx), vec![0, 1, 2]);
}

#[ui::test]
fn rows_dragged_past_the_bottom_scroll_the_view(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(200, 2, false)));
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(0, 0), 0), cx));
    let top = cell(&view, cx, 0, 0).top();
    let grip = chrome(&view, cx, TableChrome::RowGrip(row(0))).center();
    down(cx, grip);
    let viewport = cx.update(|window, _| window.viewport_size());
    held(cx, point(grip.x, viewport.height + px(20.)));
    for _ in 0..5 {
        settle(cx);
    }
    let now = view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(0, 0)).map(|b| b.top()));
    assert!(now.is_none_or(|now| now < top), "the view scrolled: {now:?} from {top:?}");
    keys(cx, "escape");
}

#[ui::test]
fn a_border_drag_sets_the_width_in_one_step_and_a_double_click_clears_it(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(2, 3, false)));
    let rem = cx.update(|window, _| window.rem_size());
    let middle = cell(&view, cx, 1, 1).center();
    hover(cx, middle);
    let border = chrome(&view, cx, TableChrome::Border(col(0))).center();
    let start = cell(&view, cx, 0, 1).left() - cell(&view, cx, 0, 0).left();
    down(cx, border);
    for step in 1..=4 {
        held(cx, point(border.x + px(20. * step as f32), border.y));
    }
    up(cx, point(border.x + px(80.), border.y));
    let set = width(&view, cx, 0).expect("a width");
    let expected = f64::from((start + px(80.)) / rem);
    assert!((set - expected).abs() < 0.5, "{set} {expected}");
    undo(&view, cx);
    assert_eq!(width(&view, cx, 0), None, "one undo step for the drag");
    // Far past the widest: held to 60 rems; a second drag is a step of its own.
    let middle = cell(&view, cx, 1, 1).center();
    hover(cx, middle);
    let border = chrome(&view, cx, TableChrome::Border(col(0))).center();
    down(cx, border);
    held(cx, point(border.x + px(5_000.), border.y));
    up(cx, point(border.x + px(5_000.), border.y));
    assert_eq!(width(&view, cx, 0), Some(60.));
    let middle = cell(&view, cx, 1, 1).center();
    hover(cx, middle);
    let border = chrome(&view, cx, TableChrome::Border(col(0))).center();
    cx.simulate_click(border, Modifiers::none());
    let down_twice = ui::MouseDownEvent {
        position: border,
        button: MouseButton::Left,
        modifiers: Modifiers::none(),
        click_count: 2,
        first_mouse: false,
    };
    cx.simulate_event(down_twice);
    up(cx, border);
    assert_eq!(width(&view, cx, 0), None, "a double click clears it");
    undo(&view, cx);
    assert_eq!(width(&view, cx, 0), Some(60.));
}

#[ui::test]
fn a_read_only_editor_takes_no_border_drag(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(2, 3, false)));
    // Where the border right of the first column is, while editable.
    let middle = cell(&view, cx, 1, 1).center();
    hover(cx, middle);
    let border = chrome(&view, cx, TableChrome::Border(col(0))).center();
    edit(&view, cx, |s, cx| s.set_preset(editor_gpui::Preset::ReadOnly, cx));
    hover(cx, middle);
    let shown =
        view.read_with(cx, |view, _| view.table_chrome_bounds(TABLE, TableChrome::Border(col(0))));
    assert!(shown.is_none(), "no border place");
    down(cx, border);
    held(cx, point(border.x + px(80.), border.y));
    up(cx, point(border.x + px(80.), border.y));
    assert_eq!(width(&view, cx, 0), None, "no width set");
}

/// Applies an edit made on another replica, as a merge.
fn remote(view: &Entity<EditorView>, cx: &mut VisualTestContext, op: editor_model::Op) {
    let bytes =
        view.read_with(cx, |view, cx| view.state().read(cx).store().export_snapshot().unwrap());
    let registry =
        view.read_with(cx, |view, cx| view.state().read(cx).snapshot().registry().clone());
    let mut other = editor_store::Store::open(registry, 7, &bytes).unwrap();
    other.read_all();
    let version = other.version();
    other.apply(&tx(vec![op]), None).unwrap();
    let updates = other.export_since(&version).unwrap();
    edit(view, cx, |s, cx| {
        s.merge(&updates, cx).unwrap();
    });
}

#[ui::test]
fn a_row_removed_elsewhere_while_it_is_dragged_lands_nowhere(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(4, 2, false)));
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(1, 0), 0), cx));
    let grip = chrome(&view, cx, TableChrome::RowGrip(row(1))).center();
    down(cx, grip);
    let below = cell(&view, cx, 3, 0).bottom() + px(2.);
    held(cx, point(grip.x, below));
    remote(&view, cx, editor_model::Op::RemoveRow { table: TABLE, row: row(1) });
    held(cx, point(grip.x, below + px(1.)));
    up(cx, point(grip.x, below + px(1.)));
    assert_eq!(rows(&view, cx), vec![0, 2, 3], "the others stay where they were");
}

#[ui::test]
fn a_table_removed_elsewhere_while_its_row_is_dragged(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 2, false)));
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(0, 0), 0), cx));
    let grip = chrome(&view, cx, TableChrome::RowGrip(row(0))).center();
    down(cx, grip);
    let below = cell(&view, cx, 2, 0).bottom() + px(2.);
    held(cx, point(grip.x, below));
    remote(&view, cx, editor_model::Op::RemoveBlock { id: TABLE });
    held(cx, point(grip.x, below + px(1.)));
    up(cx, point(grip.x, below + px(1.)));
    let gone = view.read_with(cx, |view, cx| view.state().read(cx).snapshot().get(TABLE).is_none());
    assert!(gone, "the table stays removed, and nothing panicked");
}
