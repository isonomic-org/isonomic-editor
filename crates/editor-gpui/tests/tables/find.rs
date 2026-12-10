// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Find and replace in cells: the search steps through a table's cells
//! in row order, selects matches in cells, replaces them in one undo
//! step, and reads the rows not read yet only as it reaches them, with
//! the same matches as a search of every cell.

use editor_commands::FoundIn;
use editor_gpui::{EditorState, EditorView};
use editor_model::{CellKey, Selection};
use ui::{Entity, TestAppContext, VisualTestContext};

use crate::support::*;

fn saved(rows: u128, columns: u128) -> Vec<u8> {
    store_with(rows, columns, false).export_snapshot().unwrap()
}

/// How many matches there are, and whether every cell was searched.
fn found(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> (usize, bool) {
    view.read_with(cx, |view, cx| {
        let find = view.state().read(cx).found().expect("the search is open");
        (find.matches().len(), find.complete())
    })
}

fn range(cell: CellKey, start: usize, end: usize) -> Selection {
    Selection::cell_range(TABLE, cell, start, end)
}

#[ui::test]
fn find_steps_through_cells_in_row_order(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 3, false)));
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(0, 0), 0), cx));
    edit(&view, cx, |s, cx| s.find("1", cx));
    assert_eq!(found(&view, cx), (6, true));
    assert_eq!(selection(&view, cx), range(key(0, 1), 2, 3));
    let steps = [key(1, 0), key(1, 1), key(1, 1), key(1, 2), key(2, 1), key(0, 1)];
    let mut seen = Vec::new();
    for _ in steps {
        edit(&view, cx, |s, cx| s.find_next(true, cx));
        let Selection::CellText { cell, .. } = selection(&view, cx) else { panic!("in a cell") };
        seen.push(cell);
    }
    assert_eq!(seen, steps, "row by row, round to the first");
    edit(&view, cx, |s, cx| s.find_next(false, cx));
    assert_eq!(selection(&view, cx), range(key(2, 1), 2, 3));
    // From the paragraph after the table, the search goes round to the
    // first cell that matches.
    edit(&view, cx, |s, cx| s.select(Selection::caret(AFTER, 0), cx));
    edit(&view, cx, |s, cx| s.find("2.", cx));
    assert_eq!(selection(&view, cx), range(key(2, 0), 0, 2));
}

#[ui::test]
fn the_selected_text_of_a_cell_is_what_find_looks_for(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 3, false)));
    edit(&view, cx, |s, cx| s.select(range(key(1, 2), 0, 2), cx));
    crate::common::keys(cx, "secondary-f");
    let query =
        view.read_with(cx, |view, cx| view.state().read(cx).found().unwrap().query().to_owned());
    assert_eq!(query, "1.");
    assert_eq!(selection(&view, cx), range(key(1, 2), 0, 2));
}

#[ui::test]
fn replacing_in_cells_goes_to_the_next_match_and_all_is_one_step(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 3, false)));
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(0, 0), 0), cx));
    edit(&view, cx, |s, cx| s.find(".1", cx));
    assert_eq!(selection(&view, cx), range(key(0, 1), 1, 3));
    let replaced =
        view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.replace_found(" one", cx)));
    assert!(replaced);
    assert_eq!(text(&view, cx, key(0, 1)), "0 one");
    assert_eq!(selection(&view, cx), range(key(1, 1), 1, 3));
    let count =
        view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.replace_all_found("-1", cx)));
    assert_eq!(count, 2);
    assert_eq!(text(&view, cx, key(1, 1)), "1-1");
    assert_eq!(text(&view, cx, key(2, 1)), "2-1");
    assert_eq!(found(&view, cx), (0, true));
    // One undo takes back every replacement in the cells.
    edit(&view, cx, |s, cx| s.undo(cx));
    assert_eq!(text(&view, cx, key(1, 1)), "1.1");
    assert_eq!(text(&view, cx, key(2, 1)), "2.1");
    assert_eq!(text(&view, cx, key(0, 1)), "0 one");
}

#[ui::test]
fn finding_reads_rows_only_as_far_as_the_match(cx: &mut TestAppContext) {
    const ROWS: u128 = 3_000;
    let bytes = saved(ROWS, 3);
    let (view, cx) = show_held(cx, move || EditorState::open(&bytes, 2).unwrap());
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(0, 0), 0), cx));
    let at_open = pending_rows(&view, cx);
    edit(&view, cx, |s, cx| s.find("1200.2", cx));
    assert_eq!(selection(&view, cx), range(key(1200, 2), 0, 6));
    let pending = pending_rows(&view, cx);
    assert!(pending > 1_000 && pending < at_open, "{pending} of {at_open} rows left");
    assert_eq!(found(&view, cx), (1, false), "not every cell searched yet");
    let last = view.read_with(cx, |v, cx| v.state().read(cx).store().row_pending(TABLE, row(2999)));
    assert!(last, "the last row is not read");
    // The next match lies past the rows read: they are read as the step
    // reaches them, and the step comes back round to the only match.
    edit(&view, cx, |s, cx| s.find_next(true, cx));
    assert_eq!(selection(&view, cx), range(key(1200, 2), 0, 6));
    assert_eq!(pending_rows(&view, cx), 0);
    assert_eq!(found(&view, cx), (1, true));
}

#[ui::test]
fn stepping_finds_what_a_search_of_every_cell_finds(cx: &mut TestAppContext) {
    const ROWS: u128 = 2_000;
    let bytes = saved(ROWS, 3);
    let (view, cx) = show_held(cx, move || EditorState::open(&bytes, 2).unwrap());
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(0, 0), 0), cx));
    // Every row ending in 50, then round to the start: each step goes to
    // the next, whatever was read before it.
    edit(&view, cx, |s, cx| s.find("50.1", cx));
    let mut rows = Vec::new();
    for _ in 0..25 {
        let Selection::CellText { cell, .. } = selection(&view, cx) else { panic!("in a cell") };
        rows.push(table_of(&view, cx).row_index(cell.row).unwrap());
        edit(&view, cx, |s, cx| s.find_next(true, cx));
    }
    let every: Vec<usize> = (0..ROWS as usize).filter(|r| r % 100 == 50).collect();
    assert_eq!(rows[..every.len()], every[..]);
    assert_eq!(rows[every.len()], every[0], "round to the first");
    // Back from the first goes round to the last.
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(0, 0), 0), cx));
    edit(&view, cx, |s, cx| s.find("50.1", cx));
    edit(&view, cx, |s, cx| s.find_next(false, cx));
    assert_eq!(selection(&view, cx), range(key(1950, 1), 2, 6));
    let (count, complete) = found(&view, cx);
    assert!(complete);
    assert_eq!(count, every.len());
}

#[ui::test]
fn the_background_read_completes_the_search(cx: &mut TestAppContext) {
    let bytes = saved(2_000, 3);
    let (view, cx) = show_held(cx, move || EditorState::open(&bytes, 2).unwrap());
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(0, 0), 0), cx));
    edit(&view, cx, |s, cx| s.find("0.0", cx));
    let (count, complete) = found(&view, cx);
    assert!(!complete);
    read_through(&view, cx);
    let (all, complete) = found(&view, cx);
    assert!(complete);
    // "0.0", "10.0", ... "1990.0": every row whose number ends in 0.
    assert_eq!(all, 200);
    assert!(count < all);
    let current = view.read_with(cx, |view, cx| view.state().read(cx).found().unwrap().current());
    assert_eq!(current, Some(0), "the match found first stays current");
}

#[ui::test]
fn replace_all_reads_every_cell_first(cx: &mut TestAppContext) {
    let bytes = saved(2_000, 3);
    let (view, cx) = show_held(cx, move || EditorState::open(&bytes, 2).unwrap());
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(0, 0), 0), cx));
    edit(&view, cx, |s, cx| s.find("99.2", cx));
    let count =
        view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.replace_all_found("x", cx)));
    assert_eq!(count, 20, "99.2, 199.2, ... 1999.2");
    assert_eq!(text(&view, cx, key(1999, 2)), "19x");
    assert_eq!(found(&view, cx), (0, true));
    let doc = view.read_with(cx, |view, cx| view.state().read(cx).document());
    assert!(editor_commands::find_all(&doc, "99.2").is_empty());
    let any_cell = editor_commands::find_all(&doc, "x");
    assert!(any_cell.iter().all(|(at, _)| matches!(at, FoundIn::Cell { .. })));
}
