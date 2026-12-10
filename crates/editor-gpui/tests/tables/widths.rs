// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Column widths, the column window, sideways scroll and row heights
//! (B38), and their budgets as counters at 10,000 rows by 200 columns.

use editor_gpui::{EditorState, EditorView};
use editor_model::{ColumnSetting, InlineText, Op, Selection};
use ui::{
    Entity, Modifiers, Pixels, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point,
    px,
};

use crate::common::{keys, settle};
use crate::support::*;

fn left(view: &Entity<EditorView>, cx: &mut VisualTestContext, r: u128, c: u128) -> Option<Pixels> {
    view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(r, c))).map(|b| b.origin.x)
}

fn rem(cx: &mut VisualTestContext) -> Pixels {
    cx.update(|window, _| window.rem_size())
}

fn set_width(view: &Entity<EditorView>, cx: &mut VisualTestContext, c: u128, rems: f64) {
    let op = Op::SetColumn { table: TABLE, column: col(c), set: ColumnSetting::Width(Some(rems)) };
    edit(view, cx, |s, cx| assert!(s.apply(tx(vec![op]), cx)));
}

fn offset(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> f32 {
    view.read_with(cx, |view, _| view.table_offset(TABLE))
}

fn scroll_to(view: &Entity<EditorView>, cx: &mut VisualTestContext, x: f32) {
    view.update(cx, |view, cx| view.scroll_table(TABLE, x, cx));
    settle(cx);
}

fn wheel(cx: &mut VisualTestContext, at: ui::Point<Pixels>, dx: f32, dy: f32) {
    let delta = ScrollDelta::Pixels(point(px(dx), px(dy)));
    cx.simulate_event(ScrollEvent { position: at, delta, ..Default::default() });
    settle(cx);
}

#[ui::test]
fn a_set_width_is_that_many_rems_and_the_others_share_the_row(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(2, 3, false)));
    let rem = rem(cx);
    let (a, b, c) = (left(&view, cx, 0, 0), left(&view, cx, 0, 1), left(&view, cx, 0, 2));
    let (a, b, c) = (a.unwrap(), b.unwrap(), c.unwrap());
    // Three columns without a width share the row equally.
    // The first cell's left border moves its text a pixel.
    assert!(((b - a) - (c - b)).abs() < px(1.5), "{a:?} {b:?} {c:?}");
    assert!(b - a > rem * 6., "wider than the least width: {:?}", b - a);
    set_width(&view, cx, 0, 10.);
    let (a, b, c) = (left(&view, cx, 0, 0), left(&view, cx, 0, 1), left(&view, cx, 0, 2));
    let (a, b, c) = (a.unwrap(), b.unwrap(), c.unwrap());
    assert!(((b - a) - rem * 10.).abs() < px(1.5), "ten rems: {:?}", b - a);
    assert!(c - b > rem * 10., "the others take the rest: {:?}", c - b);
    assert_eq!(offset(&view, cx), 0., "a table that fits does not scroll");
}

#[ui::test]
fn columns_past_the_row_scroll_sideways_and_keep_the_least_width(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 40, false)));
    let rem = rem(cx);
    let (a, b) = (left(&view, cx, 0, 0).unwrap(), left(&view, cx, 0, 1).unwrap());
    assert!(((b - a) - rem * 6.).abs() < px(1.5), "the least width: {:?}", b - a);
    assert!(left(&view, cx, 0, 39).is_none(), "a column out of view is not built");
    let version = |cx: &mut VisualTestContext| {
        view.read_with(cx, |view, cx| view.state().read(cx).store().version())
    };
    let before = version(cx);
    scroll_to(&view, cx, 1e9);
    assert!(offset(&view, cx) > 0., "scrolled to its end");
    assert!(left(&view, cx, 0, 39).is_some(), "the last column is built");
    assert!(left(&view, cx, 0, 0).is_none(), "the first is not");
    // Every row scrolls together.
    let (top, below) = (left(&view, cx, 0, 39).unwrap(), left(&view, cx, 2, 39).unwrap());
    assert!((top - below).abs() < px(1.));
    // The offset is the view's: the document did not change.
    assert_eq!(version(cx), before);
}

#[ui::test]
fn a_sideways_wheel_scrolls_the_table_and_an_upright_one_the_editor(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 40, false)));
    let cell = view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(1, 1))).unwrap();
    let at = cell.center();
    wheel(cx, at, -120., 0.);
    assert_eq!(offset(&view, cx), 120., "the table scrolled");
    wheel(cx, at, 0., -40.);
    assert_eq!(offset(&view, cx), 120., "an upright wheel leaves the table");
    // Shift turns an upright wheel sideways.
    let delta = ScrollDelta::Pixels(point(px(0.), px(-30.)));
    let modifiers = Modifiers::shift();
    cx.simulate_event(ScrollEvent { position: at, delta, modifiers, ..Default::default() });
    settle(cx);
    assert_eq!(offset(&view, cx), 150.);
    wheel(cx, at, 1e6, 0.);
    assert_eq!(offset(&view, cx), 0., "held to the table's start");
}

#[ui::test]
fn a_table_that_fits_lets_a_sideways_wheel_through(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 2, false)));
    let cell = view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(1, 1))).unwrap();
    wheel(cx, cell.center(), -120., 0.);
    assert_eq!(offset(&view, cx), 0.);
}

#[ui::test]
fn the_caret_brings_its_cell_into_view(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 40, false)));
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(1, 30), 0), cx));
    assert!(offset(&view, cx) > 0.);
    let cell = view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(1, 30)));
    let viewport = cx.update(|window, _| window.viewport_size());
    let cell = cell.expect("the caret's cell is built");
    assert!(cell.origin.x >= px(0.) && cell.origin.x + cell.size.width <= viewport.width);
    // Typing goes in, and moving within the cell keeps the offset.
    let before = offset(&view, cx);
    crate::common::type_text(cx, "x");
    assert_eq!(text(&view, cx, key(1, 30)), "x1.30");
    assert_eq!(offset(&view, cx), before);
    // Shift-Tab back to column 29 and on to column 0 follows it.
    for _ in 0..29 {
        keys(cx, "shift-tab");
    }
    assert_eq!(selection(&view, cx), Selection::cell_caret(TABLE, key(1, 1), 3));
    keys(cx, "shift-tab");
    assert_eq!(offset(&view, cx), 0.);
}

#[ui::test]
fn a_row_is_as_tall_as_its_tallest_cell_also_out_of_view(cx: &mut TestAppContext) {
    let mut store = store_with(3, 40, false);
    let tall = InlineText::plain(&"word ".repeat(16));
    let op = Op::ReplaceCellText { table: TABLE, cell: key(1, 0), range: 0..3, with: tall };
    store.apply(&tx(vec![op]), None).unwrap();
    let (view, cx) = show(cx, || EditorState::over(store));
    let top = |cx: &mut VisualTestContext, r, c| {
        view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(r, c))).map(|b| b.origin.y)
    };
    let gap = top(cx, 2, 1).unwrap() - top(cx, 1, 1).unwrap();
    let line = cx.update(|window, _| window.line_height());
    assert!(gap > line * 4., "the tall cell's row is tall: {gap:?}");
    let short = top(cx, 1, 1).unwrap() - top(cx, 0, 1).unwrap();
    assert!(short < line * 2., "the others are one line: {short:?}");
    let measured = view.read_with(cx, |view, _| view.table_counts().measured);
    // The tall cell scrolls out; its row keeps its height.
    scroll_to(&view, cx, 1e9);
    assert!(top(cx, 1, 0).is_none());
    let (one, two) = (top(cx, 1, 39).unwrap(), top(cx, 2, 39).unwrap());
    assert!(((two - one) - gap).abs() < px(1.), "{:?} {gap:?}", two - one);
    // Scrolling back measures nothing it measured before.
    let after = view.read_with(cx, |view, _| view.table_counts().measured);
    scroll_to(&view, cx, 0.);
    assert!(top(cx, 1, 0).is_some());
    scroll_to(&view, cx, 1e9);
    scroll_to(&view, cx, 0.);
    let back = view.read_with(cx, |view, _| view.table_counts().measured);
    assert!(after > measured, "the far columns were new");
    assert_eq!(back, after, "nothing measured twice");
}

/// How far past the window's edges the list lays rows out, in pixels:
/// the view's overdraw.
const OVERDRAW: f32 = 600.;

/// 10,000 rows by 200 columns, the first five filled: the table's cell
/// limit (B35).
fn widest() -> editor_store::Store {
    store_filled(10_000, 200, 5)
}

/// One row short of the table's row limit, to take one more.
fn widest_but_one() -> editor_store::Store {
    store_filled(9_999, 200, 5)
}

#[ui::test]
fn a_frame_of_a_ten_thousand_by_two_hundred_table_builds_the_cells_in_view(
    cx: &mut TestAppContext,
) {
    let (view, cx) = show(cx, || EditorState::over(widest()));
    assert_eq!(view.read_with(cx, |view, _| view.listed_count()), 10_001);
    let rem = rem(cx);
    let viewport = cx.update(|window, _| window.viewport_size());
    let in_view = (viewport.width / (rem * 6.)).ceil() as usize + 1;
    let line = cx.update(|window, _| window.line_height());
    let check = |cx: &mut VisualTestContext| {
        view.update(cx, |_, cx| cx.notify());
        settle(cx);
        let counts = view.read_with(cx, |view, _| view.table_counts());
        // Rows in view, and those the list lays out past each edge.
        let most_rows = ((viewport.height + px(2. * OVERDRAW)) / line).ceil() as usize + 2;
        assert!(counts.frame_rows > 0 && counts.frame_rows <= most_rows, "{counts:?} {most_rows}");
        assert!(counts.frame_built <= counts.frame_rows * (in_view + 2), "{counts:?} {in_view}");
        counts
    };
    let first = check(cx);
    // Sideways, and far down, the budget holds.
    scroll_to(&view, cx, 6_000.);
    check(cx);
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(9_000, 150), 0), cx));
    let far = check(cx);
    assert!(left(&view, cx, 9_000, 150).is_some(), "the caret's cell is built");
    assert!(far.built > first.built);
}

#[ui::test]
fn scrolling_sideways_over_measured_rows_measures_nothing(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(widest()));
    let measured =
        |cx: &mut VisualTestContext| view.read_with(cx, |view, _| view.table_counts().measured);
    for x in [0., 2_000., 4_000., 2_000., 0.] {
        scroll_to(&view, cx, x);
    }
    let once = measured(cx);
    for x in [2_000., 4_000., 2_000., 0., 4_000.] {
        scroll_to(&view, cx, x);
    }
    assert_eq!(measured(cx), once, "every cell was built once before");
}

#[ui::test]
fn a_row_inserted_in_a_wide_table_is_one_row_for_the_list_to_lay_out(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(widest_but_one()));
    let before = (counts(&view, cx), view.read_with(cx, |view, _| view.table_counts()));
    let insert = Op::InsertRow { table: TABLE, index: 3, row: row(20_000) };
    edit(&view, cx, |s, cx| assert!(s.apply(tx(vec![insert]), cx)));
    let after = (counts(&view, cx), view.read_with(cx, |view, _| view.table_counts()));
    assert_eq!(after.0.rows - before.0.rows, 10_000, "that table's rows, listed again");
    // The list lays out the one new row again (`spliced` counts rows
    // given to it); of the cells, only the new row's in view are measured.
    assert_eq!(after.1.spliced - before.1.spliced, 1, "one row for the list");
    let rem = rem(cx);
    let viewport = cx.update(|window, _| window.viewport_size());
    let in_view = (viewport.width / (rem * 6.)).ceil() as usize + 1;
    let measured = after.1.measured - before.1.measured;
    assert!(measured <= in_view + 2, "the new row's cells alone: {measured} {in_view}");
    // A keystroke in a cell still projects one leaf and lists no row.
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(2, 1), 0), cx));
    let typed = counts(&view, cx);
    edit(&view, cx, |s, cx| s.insert_text("x", cx));
    let now = counts(&view, cx);
    assert_eq!((now.cells - typed.cells, now.rows - typed.rows), (1, 0));
}
