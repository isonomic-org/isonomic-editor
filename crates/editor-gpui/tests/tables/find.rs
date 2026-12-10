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

const SECOND: editor_model::BlockId = editor_model::BlockId(12);

/// [`store_with`]'s table and paragraph, then a second table of `rows`
/// by three whose cells hold "t" and their place, "tr.c".
fn two_tables(rows: u128) -> Vec<u8> {
    use editor_model::{BlockDraft, Column, ColumnId, InlineText, Op, RowId, TableDraft};
    let mut store = store_with(rows, 3, false);
    let (second_row, second_col) = (|r: u128| RowId(500_000 + r), |c: u128| ColumnId(900_000 + c));
    let mut draft = TableDraft::new(
        (0..rows).map(second_row).collect(),
        (0..3).map(|c| Column::new(second_col(c))).collect(),
    );
    for r in 0..rows {
        for c in 0..3 {
            let text = InlineText::plain(&format!("t{r}.{c}"));
            draft = draft.cell(CellKey::new(second_row(r), second_col(c)), text);
        }
    }
    let block = BlockDraft::new(SECOND, "table").table(draft);
    store.apply(&tx(vec![Op::InsertBlock { parent: None, index: 2, block }]), None).unwrap();
    store.export_snapshot().unwrap()
}

fn pending_in(
    view: &Entity<EditorView>,
    cx: &mut VisualTestContext,
    table: editor_model::BlockId,
) -> usize {
    view.read_with(cx, |view, cx| {
        let state = view.state().read(cx);
        let doc = state.snapshot();
        let rows = doc.get(table).and_then(|b| b.content.table()).unwrap().rows().to_vec();
        rows.iter().filter(|row| state.store().row_pending(table, **row)).count()
    })
}

#[ui::test]
fn an_empty_query_reads_no_row(cx: &mut TestAppContext) {
    let bytes = saved(2_000, 3);
    let (view, cx) = show_held(cx, move || EditorState::open(&bytes, 2).unwrap());
    let before = pending_rows(&view, cx);
    assert!(before > 1_000);
    edit(&view, cx, |s, cx| s.find("", cx));
    assert_eq!(pending_rows(&view, cx), before);
    edit(&view, cx, |s, cx| s.find_next(true, cx));
    edit(&view, cx, |s, cx| s.find_next(false, cx));
    assert_eq!(pending_rows(&view, cx), before);
    // Opening the bar with nothing selected looks for nothing yet.
    crate::common::keys(cx, "secondary-f");
    assert_eq!(pending_rows(&view, cx), before);
    assert_eq!(found(&view, cx).0, 0);
}

#[ui::test]
fn selected_cells_find_from_their_first_cell_in_table_order(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 3, false)));
    // The anchor is the bottom right; the first in table order the top left.
    let cells = Selection::Cells {
        table: TABLE,
        rows: vec![row(2), row(1)],
        columns: vec![col(2), col(1)],
    };
    edit(&view, cx, |s, cx| s.select(cells, cx));
    edit(&view, cx, |s, cx| s.find(".", cx));
    assert_eq!(selection(&view, cx), range(key(1, 1), 1, 2));
}

#[ui::test]
fn finding_into_a_second_table_reads_only_the_rows_on_the_way(cx: &mut TestAppContext) {
    let bytes = two_tables(2_000);
    let (view, cx) = show_held(cx, move || EditorState::open(&bytes, 2).unwrap());
    // The caret in the middle of the first table: rows not read lie
    // before it and after it, and all of the second table.
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(1_000, 0), 0), cx));
    let first_before = pending_in(&view, cx, TABLE);
    assert!(view.read_with(cx, |v, cx| v.state().read(cx).store().row_pending(TABLE, row(500))));
    edit(&view, cx, |s, cx| s.find("t3.1", cx));
    let Selection::CellText { table, anchor, head, .. } = selection(&view, cx) else {
        panic!("in a cell")
    };
    assert_eq!((table, anchor, head), (SECOND, 0, 4));
    // The first table's rows after the caret were read on the way, the
    // ones before it were not, and the second table only near its top.
    assert!(view.read_with(cx, |v, cx| v.state().read(cx).store().row_pending(TABLE, row(500))));
    assert!(pending_in(&view, cx, TABLE) < first_before);
    let second = pending_in(&view, cx, SECOND);
    assert!(second > 1_500, "{second} rows of the second table left");
    assert_eq!(found(&view, cx), (1, false));
    // Going back from there finds the match in the first table's rows
    // before the caret, which are read as the step reaches them.
    edit(&view, cx, |s, cx| s.find("3.1", cx));
    edit(&view, cx, |s, cx| s.find_next(false, cx));
    let Selection::CellText { table, cell, .. } = selection(&view, cx) else { panic!("in a cell") };
    assert_eq!((table, cell), (TABLE, key(1_993, 1)));
}

#[ui::test]
fn stepping_back_reads_the_rows_before_as_it_reaches_them(cx: &mut TestAppContext) {
    let bytes = saved(2_000, 3);
    let (view, cx) = show_held(cx, move || EditorState::open(&bytes, 2).unwrap());
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(1_500, 0), 0), cx));
    edit(&view, cx, |s, cx| s.find("00.1", cx));
    assert_eq!(selection(&view, cx), range(key(1_500, 1), 2, 6));
    let pending = |view: &Entity<EditorView>, cx: &mut VisualTestContext, r: u128| {
        view.read_with(cx, |v, cx| v.state().read(cx).store().row_pending(TABLE, row(r)))
    };
    assert!(pending(&view, cx, 1_400), "not read yet");
    edit(&view, cx, |s, cx| s.find_next(false, cx));
    assert_eq!(selection(&view, cx), range(key(1_400, 1), 2, 6));
    edit(&view, cx, |s, cx| s.find_next(false, cx));
    assert_eq!(selection(&view, cx), range(key(1_300, 1), 2, 6));
    assert!(pending(&view, cx, 100), "rows far before are not read");
    assert!(!found(&view, cx).1);
}
