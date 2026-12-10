// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Row heights (B38) follow what a cell's height depends on: its text,
//! here or from another replica, its column's width, the text size, and
//! a row read after opening. And the scrollbar of a wide table.

use editor_gpui::{EditorState, EditorView};
use editor_model::{ColumnSetting, InlineText, Op};
use editor_store::Store;
use ui::base::ScrollbarHandle as _;
use ui::{Entity, Pixels, TestAppContext, VisualTestContext, point, px};

use crate::common::settle;
use crate::support::*;

/// A table of `rows` by three whose cell 1.0 holds many words, so
/// that row 1 is several lines tall.
fn tall(rows: u128) -> Store {
    let mut store = store_with(rows, 3, false);
    let text = InlineText::plain(&"word ".repeat(40));
    let op = Op::ReplaceCellText { table: TABLE, cell: key(1, 0), range: 0..3, with: text };
    store.apply(&tx(vec![op]), None).unwrap();
    store
}

/// How tall row 1 is drawn: from its top to the top of row 2, read in
/// the column that holds short text.
fn row_one(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Pixels {
    let top = |cx: &mut VisualTestContext, r| {
        view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(r, 2))).expect("drawn").top()
    };
    top(cx, 2) - top(cx, 1)
}

fn line(cx: &mut VisualTestContext) -> Pixels {
    cx.update(|window, _| window.line_height())
}

fn replace(view: &Entity<EditorView>, cx: &mut VisualTestContext, with: &str) {
    let len = text(view, cx, key(1, 0)).len();
    let with = InlineText::plain(with);
    let op = Op::ReplaceCellText { table: TABLE, cell: key(1, 0), range: 0..len, with };
    edit(view, cx, |s, cx| assert!(s.apply(tx(vec![op]), cx)));
    settle(cx);
}

#[ui::test]
fn a_tall_row_shrinks_when_the_text_gets_smaller(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(tall(3)));
    let before = row_one(&view, cx);
    assert!(before > line(cx) * 3., "{before:?}");
    let measured = view.read_with(cx, |view, _| view.table_counts().measured);
    let rem = cx.update(|window, _| window.rem_size());
    cx.update(|window, _| window.set_rem_size(rem * 0.5));
    view.update(cx, |_, cx| cx.notify());
    settle(cx);
    settle(cx);
    let after = row_one(&view, cx);
    assert!(after < before * 0.75, "the row shrank: {before:?} to {after:?}");
    let again = view.read_with(cx, |view, _| view.table_counts().measured);
    assert!(again >= measured + 9, "every cell in view measured again: {measured} {again}");
}

#[ui::test]
fn a_cell_edited_shorter_shrinks_its_row_and_longer_grows_it(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(tall(3)));
    let tall_row = row_one(&view, cx);
    replace(&view, cx, "short");
    let short = row_one(&view, cx);
    assert!(short < tall_row / 2., "{tall_row:?} to {short:?}");
    assert!(short < line(cx) * 2., "one line: {short:?}");
    replace(&view, cx, &"word ".repeat(40));
    assert!((row_one(&view, cx) - tall_row).abs() < px(1.), "tall again");
}

#[ui::test]
fn a_narrower_column_makes_its_row_taller(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(tall(3)));
    replace(&view, cx, &"word ".repeat(12));
    let shared = row_one(&view, cx);
    let op = Op::SetColumn { table: TABLE, column: col(0), set: ColumnSetting::Width(Some(8.)) };
    edit(&view, cx, |s, cx| assert!(s.apply(tx(vec![op]), cx)));
    settle(cx);
    let narrow = row_one(&view, cx);
    assert!(narrow > shared * 1.5, "{shared:?} to {narrow:?}");
    edit(&view, cx, |s, cx| s.undo(cx));
    settle(cx);
    assert!((row_one(&view, cx) - shared).abs() < px(1.), "back with the width");
}

#[ui::test]
fn a_remote_edit_of_a_cell_changes_its_rows_height(cx: &mut TestAppContext) {
    let store = tall(3);
    let bytes = store.export_snapshot().unwrap();
    let mut other = Store::open(store.snapshot().registry().clone(), 2, &bytes).unwrap();
    other.read_all();
    let (view, cx) = show(cx, || EditorState::over(store));
    let tall_row = row_one(&view, cx);
    let version = view.read_with(cx, |view, cx| view.state().read(cx).store().version());
    let len = "word ".repeat(40).len();
    let op = Op::ReplaceCellText {
        table: TABLE,
        cell: key(1, 0),
        range: 0..len,
        with: InlineText::plain("x"),
    };
    other.apply(&tx(vec![op]), None).unwrap();
    let updates = other.export_since(&version).unwrap();
    edit(&view, cx, |s, cx| {
        s.merge(&updates, cx).unwrap();
    });
    settle(cx);
    let now = row_one(&view, cx);
    assert!(now < tall_row / 2., "{tall_row:?} to {now:?}");
}

#[ui::test]
fn a_row_read_after_opening_takes_its_tall_cells_height(cx: &mut TestAppContext) {
    let store = tall(3);
    let bytes = store.export_snapshot().unwrap();
    let registry = store.snapshot().registry().clone();
    let (view, cx) =
        show_held(cx, move || EditorState::over(Store::open(registry, 2, &bytes).unwrap()));
    // The rows in view are read before they are drawn: the tall one is
    // tall in the first frame.
    assert!(row_one(&view, cx) > line(cx) * 3.);
    assert_eq!(text(&view, cx, key(1, 0)), "word ".repeat(40));
}

#[ui::test]
fn a_wide_table_has_a_scrollbar_that_scrolls_it(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 40, false)));
    let bar = view.read_with(cx, |view, _| view.table_scrollbar(TABLE)).expect("a scrollbar");
    let (viewport, content) = (bar.viewport_bounds(), bar.content_size());
    let last = view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(2, 0))).unwrap();
    assert!(viewport.size.width > px(0.) && viewport.bottom() >= last.bottom());
    assert!(content.width > viewport.size.width, "wider than its rows");
    bar.set_offset(point(px(-150.), px(0.)));
    view.update(cx, |_, cx| cx.notify());
    settle(cx);
    assert_eq!(view.read_with(cx, |view, _| view.table_offset(TABLE)), 150.);
    assert_eq!(bar.offset().x, px(-150.));
    // Past its end it holds at the end.
    bar.set_offset(point(px(-1e9), px(0.)));
    let end = view.read_with(cx, |view, _| view.table_offset(TABLE));
    assert!((end - f32::from(content.width - viewport.size.width)).abs() < 2., "{end}");
}

#[ui::test]
fn a_table_that_fits_has_no_scrollbar(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 3, false)));
    assert!(view.read_with(cx, |view, _| view.table_scrollbar(TABLE)).is_none());
}
