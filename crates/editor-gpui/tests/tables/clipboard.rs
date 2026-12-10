// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Copy, cut and paste of cells in the view (B41): selected cells copy
//! as a table, cut clears them in one step, a paste into cells reads the
//! rows it touches first (B36), and a copy too large to paste back puts
//! its text alone on the clipboard.

use std::sync::Arc;

use editor_gpui::{EditorState, EditorView};
use editor_model::{Limits, Selection};
use editor_store::Store;
use ui::{ClipboardItem, Entity, TestAppContext, VisualTestContext};

use crate::common::keys;
use crate::support::*;

fn cells(rows: &[u128], columns: &[u128]) -> Selection {
    Selection::Cells {
        table: TABLE,
        rows: rows.iter().map(|r| row(*r)).collect(),
        columns: columns.iter().map(|c| col(*c)).collect(),
    }
}

fn at(view: &Entity<EditorView>, cx: &mut VisualTestContext, to: Selection) {
    edit(view, cx, |s, cx| s.select(to, cx));
}

#[ui::test]
fn copied_cells_paste_back_cell_by_cell_in_one_step(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 3, false)));
    at(&view, cx, cells(&[0, 1], &[0, 1]));
    keys(cx, "secondary-c");
    let item = cx.read_from_clipboard().expect("copied");
    let copied = item.text().unwrap();
    assert!(copied.starts_with("| 0.0 | 0.1 |"), "a pipe table: {copied}");
    assert!(item.metadata().is_some(), "with the typed payload");
    // Pasted with the caret in the bottom-right cell: right and down,
    // with a row and a column added.
    at(&view, cx, Selection::cell_caret(TABLE, key(2, 2), 0));
    keys(cx, "secondary-v");
    let table = table_of(&view, cx);
    assert_eq!((table.rows().len(), table.columns().len()), (4, 4));
    assert_eq!(text_at(&view, cx, 2, 2), "0.0");
    assert_eq!(text_at(&view, cx, 3, 3), "1.1");
    assert_eq!(text(&view, cx, key(0, 0)), "0.0", "the copied cells stay");
    let Selection::Cells { rows, columns, .. } = selection(&view, cx) else { panic!() };
    assert_eq!((rows.len(), columns.len()), (2, 2), "the pasted cells end selected");
    edit(&view, cx, |s, cx| s.undo(cx));
    let table = table_of(&view, cx);
    assert_eq!((table.rows().len(), table.columns().len()), (3, 3), "one undo step");
    assert_eq!(text(&view, cx, key(2, 2)), "2.2");
}

/// The text of the cell at row `r` and column `c` by place.
fn text_at(view: &Entity<EditorView>, cx: &mut VisualTestContext, r: usize, c: usize) -> String {
    let table = table_of(view, cx);
    let cell = editor_model::CellKey::new(table.rows()[r], table.columns()[c].id);
    table.cell(cell).map_or(String::new(), |text| text.text().to_owned())
}

#[ui::test]
fn cut_copies_the_cells_and_clears_them_in_one_step(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 3, false)));
    at(&view, cx, cells(&[1], &[1, 2]));
    keys(cx, "secondary-x");
    let copied = cx.read_from_clipboard().and_then(|item| item.text()).unwrap();
    assert!(copied.contains("1.1") && copied.contains("1.2"), "{copied}");
    assert_eq!(
        (text_at(&view, cx, 1, 1), text_at(&view, cx, 1, 2)),
        (String::new(), String::new())
    );
    let table = table_of(&view, cx);
    assert_eq!((table.rows().len(), table.columns().len()), (3, 3), "no row or column goes");
    edit(&view, cx, |s, cx| s.undo(cx));
    assert_eq!(text(&view, cx, key(1, 2)), "1.2");
}

#[ui::test]
fn text_with_tabs_pastes_as_a_grid_and_plain_paste_as_written(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(2, 2, false)));
    at(&view, cx, Selection::cell_caret(TABLE, key(0, 0), 0));
    cx.write_to_clipboard(ClipboardItem::new_string("a\tb\nc\td".to_owned()));
    keys(cx, "secondary-v");
    let texts: Vec<_> =
        [(0, 0), (0, 1), (1, 0), (1, 1)].map(|(r, c)| text(&view, cx, key(r, c))).into();
    assert_eq!(texts, ["a", "b", "c", "d"]);
    at(&view, cx, Selection::cell_caret(TABLE, key(1, 1), 1));
    edit(&view, cx, |s, cx| s.paste_plain("x\ty", cx));
    assert_eq!(text(&view, cx, key(1, 1)), "dx\ty");
    assert_eq!(selection(&view, cx), Selection::cell_caret(TABLE, key(1, 1), 4));
}

#[ui::test]
fn a_paste_into_rows_not_read_yet_reads_them_first(cx: &mut TestAppContext) {
    let rows = 2_000;
    let bytes = store_with(rows, 2, false).export_snapshot().unwrap();
    let (view, cx) = show_held(cx, move || EditorState::open(&bytes, 2).unwrap());
    let last = row(rows - 1);
    let pending = |view: &Entity<EditorView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |view, cx| view.state().read(cx).store().row_pending(TABLE, last))
    };
    assert!(pending(&view, cx));
    at(&view, cx, Selection::cell_caret(TABLE, key(0, 0), 0));
    let grid: String = (0..rows).map(|_| "x\ty\n").collect();
    edit(&view, cx, |s, cx| s.paste(&grid, cx));
    assert!(!pending(&view, cx), "the rows it touches were read");
    let last_row = (text(&view, cx, key(rows - 1, 0)), text(&view, cx, key(rows - 1, 1)));
    assert_eq!(last_row, ("x".to_owned(), "y".to_owned()), "replaced, not put before the text");
    assert_eq!(table_of(&view, cx).columns().len(), 2);
}

#[ui::test]
fn a_copy_too_large_to_paste_back_puts_its_text_alone(cx: &mut TestAppContext) {
    let limits = Limits { paste_bytes: 200, ..Limits::default() };
    let full = store_with(3, 3, false);
    let bytes = full.export_snapshot().unwrap();
    let registry: Arc<_> = full.snapshot().registry().clone();
    let mut store = Store::open_with_limits(registry, 2, &bytes, limits).unwrap();
    store.read_all();
    let (view, cx) = show(cx, move || EditorState::over(store));
    at(&view, cx, cells(&[0, 1, 2], &[0, 1, 2]));
    let copied = view.read_with(cx, |view, cx| view.state().read(cx).copy_with_payload()).unwrap();
    assert!(copied.payload.is_empty(), "the payload would pass the paste limit");
    assert!(copied.markdown.contains("2.2"));
    keys(cx, "secondary-c");
    let item = cx.read_from_clipboard().unwrap();
    assert!(item.metadata().is_none(), "the text goes alone");
}

#[ui::test]
fn text_past_the_paste_limit_changes_nothing_in_a_table(cx: &mut TestAppContext) {
    let limits = Limits { paste_bytes: 64, ..Limits::default() };
    let full = store_with(2, 2, false);
    let bytes = full.export_snapshot().unwrap();
    let registry: Arc<_> = full.snapshot().registry().clone();
    let mut store = Store::open_with_limits(registry, 2, &bytes, limits).unwrap();
    store.read_all();
    let (view, cx) = show(cx, move || EditorState::over(store));
    at(&view, cx, Selection::cell_caret(TABLE, key(0, 0), 0));
    let before = text(&view, cx, key(0, 0));
    // Tabs and line breaks count: the text is refused before it is split.
    let grid: String = (0..40).map(|_| "\t\n").collect();
    edit(&view, cx, |s, cx| s.paste_plain(&grid, cx));
    edit(&view, cx, |s, cx| s.paste(&grid, cx));
    assert_eq!(text(&view, cx, key(0, 0)), before);
    assert_eq!(table_of(&view, cx).rows().len(), 2);
}
