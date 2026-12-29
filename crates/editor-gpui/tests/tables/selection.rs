// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Selecting cells with the keys (B37): Shift with an arrow in a cell
//! and with cells selected, Home and End, Escape, select-all, and the
//! keys with cells selected: clearing, typing, marks, Tab and Enter,
//! and the commands on whole blocks, which do nothing there.

use editor_gpui::{EditorState, EditorView};
use editor_model::{BlockId, CellKey, ColumnId, MarkKind, RowId, Selection};
use ui::{Entity, TestAppContext, VisualTestContext};

use crate::common::{keys, type_text};
use crate::support::*;

fn caret(cell: CellKey, offset: usize) -> Selection {
    Selection::cell_caret(TABLE, cell, offset)
}

fn at(view: &Entity<EditorView>, cx: &mut VisualTestContext, to: Selection) {
    edit(view, cx, |s, cx| s.select(to, cx));
}

/// The cells from row `r0`, column `c0` (the anchor's) to `r1`, `c1`
/// (the head's), listed as a selection lists them.
fn cells(rows: &[u128], columns: &[u128]) -> Selection {
    Selection::Cells {
        table: TABLE,
        rows: rows.iter().map(|r| row(*r)).collect::<Vec<RowId>>(),
        columns: columns.iter().map(|c| col(*c)).collect::<Vec<ColumnId>>(),
    }
}

#[ui::test]
fn shift_with_an_arrow_grows_the_text_then_the_cells(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 3, false)));
    at(&view, cx, caret(key(1, 1), 1));
    keys(cx, "shift-right");
    assert_eq!(selection(&view, cx), Selection::cell_range(TABLE, key(1, 1), 1, 2));
    keys(cx, "shift-right");
    assert_eq!(selection(&view, cx), Selection::cell_range(TABLE, key(1, 1), 1, 3));
    // Where the caret would leave the cell: this cell and the next one.
    keys(cx, "shift-right");
    assert_eq!(selection(&view, cx), cells(&[1], &[1, 2]));
    keys(cx, "shift-down");
    assert_eq!(selection(&view, cx), cells(&[1, 2], &[1, 2]));
    keys(cx, "shift-down shift-right");
    assert_eq!(selection(&view, cx), cells(&[1, 2], &[1, 2]), "stops at the table's edge");
    // Back past the anchor, the rectangle shrinks and grows the other way.
    keys(cx, "shift-left shift-left");
    assert_eq!(selection(&view, cx), cells(&[1, 2], &[1, 0]));
    keys(cx, "shift-up shift-up");
    assert_eq!(selection(&view, cx), cells(&[1, 0], &[1, 0]));
    // The arrows alone step to one cell beside the head's.
    keys(cx, "right");
    assert_eq!(selection(&view, cx), Selection::cell(TABLE, key(0, 1)));
}

#[ui::test]
fn shift_left_at_a_cells_start_and_shift_up_on_its_line_take_cells(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 3, false)));
    at(&view, cx, caret(key(1, 1), 0));
    keys(cx, "shift-left");
    assert_eq!(selection(&view, cx), cells(&[1], &[1, 0]));
    at(&view, cx, caret(key(1, 1), 2));
    keys(cx, "shift-up");
    assert_eq!(selection(&view, cx), cells(&[1, 0], &[1]));
    at(&view, cx, caret(key(0, 0), 0));
    keys(cx, "shift-left");
    assert_eq!(selection(&view, cx), caret(key(0, 0), 0), "nothing past the table's edge");
}

#[ui::test]
fn home_and_end_go_to_the_cells_line_edges_and_extend_with_shift(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(2, 2, false)));
    at(&view, cx, caret(key(1, 0), 1));
    keys(cx, "end");
    assert_eq!(selection(&view, cx), caret(key(1, 0), 3));
    keys(cx, "home");
    assert_eq!(selection(&view, cx), caret(key(1, 0), 0));
    keys(cx, "shift-end");
    assert_eq!(selection(&view, cx), Selection::cell_range(TABLE, key(1, 0), 0, 3));
    keys(cx, "shift-home");
    assert_eq!(selection(&view, cx), caret(key(1, 0), 0));
    at(&view, cx, caret(key(1, 0), 3));
    keys(cx, "word-shift-left");
    assert_eq!(selection(&view, cx), Selection::cell_range(TABLE, key(1, 0), 3, 0));
}

#[ui::test]
fn escape_lifts_a_cells_text_to_the_cell_then_to_the_table(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(2, 2, false)));
    at(&view, cx, Selection::cell_range(TABLE, key(1, 1), 0, 2));
    keys(cx, "escape");
    assert_eq!(selection(&view, cx), Selection::cell(TABLE, key(1, 1)));
    keys(cx, "escape");
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![TABLE]));
    at(&view, cx, cells(&[0, 1], &[0, 1]));
    keys(cx, "escape");
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![TABLE]));
}

#[ui::test]
fn enter_with_cells_selected_puts_the_caret_at_the_end_of_the_head_cell(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 3, false)));
    at(&view, cx, cells(&[0, 1], &[0, 2]));
    let undo = can_undo(&view, cx);
    keys(cx, "enter");
    assert_eq!(selection(&view, cx), caret(key(1, 2), 3));
    assert_eq!(can_undo(&view, cx), undo, "it only selects");
}

fn all_texts(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<String> {
    let mut out = Vec::new();
    for r in 0..3 {
        for c in 0..3 {
            out.push(text(view, cx, key(r, c)));
        }
    }
    out
}

#[ui::test]
fn backspace_and_delete_clear_the_selected_cells_in_one_step(cx: &mut TestAppContext) {
    for key_name in ["backspace", "delete"] {
        let (view, cx) = show(cx, || EditorState::over(store_with(3, 3, false)));
        let before = all_texts(&view, cx);
        let selected = cells(&[2, 1], &[0, 1]);
        at(&view, cx, selected.clone());
        keys(cx, key_name);
        for r in 0..3 {
            for c in 0..3 {
                let cleared = (1..3).contains(&r) && c < 2;
                let want = if cleared { String::new() } else { format!("{r}.{c}") };
                assert_eq!(text(&view, cx, key(r, c)), want, "{key_name}: {r}.{c}");
            }
        }
        let table = table_of(&view, cx);
        assert_eq!((table.rows().len(), table.columns().len()), (3, 3), "rows and columns stay");
        assert_eq!(selection(&view, cx), selected, "the cells stay selected");
        edit(&view, cx, |s, cx| s.undo(cx));
        assert_eq!(all_texts(&view, cx), before, "{key_name}: one undo step");
        assert_eq!(selection(&view, cx), selected, "undo gives the cells back");
    }
}

#[ui::test]
fn typing_with_cells_selected_replaces_the_anchor_cells_text(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 3, false)));
    at(&view, cx, cells(&[1, 2], &[1, 2]));
    type_text(cx, "x");
    assert_eq!(text(&view, cx, key(1, 1)), "x");
    assert_eq!(selection(&view, cx), caret(key(1, 1), 1), "the caret stays there");
    assert_eq!(text(&view, cx, key(2, 2)), "2.2", "the other cells keep their text");
    // One undo step, which gives the cells back.
    edit(&view, cx, |s, cx| s.undo(cx));
    assert_eq!(text(&view, cx, key(1, 1)), "1.1");
    assert_eq!(selection(&view, cx), cells(&[1, 2], &[1, 2]));
    // Typed by a key, the same.
    edit(&view, cx, |s, cx| s.insert_text("y", cx));
    assert_eq!(text(&view, cx, key(1, 1)), "y");
    edit(&view, cx, |s, cx| s.undo(cx));
    assert_eq!(selection(&view, cx), cells(&[1, 2], &[1, 2]));
}

#[ui::test]
fn a_mark_key_marks_all_text_of_the_selected_cells_in_one_step(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 3, false)));
    let bold = |view: &Entity<EditorView>, cx: &mut VisualTestContext, r, c| {
        let table = table_of(view, cx);
        let cell = table.cell(key(r, c)).cloned().unwrap_or_default();
        !cell.runs().is_empty() && cell.runs().iter().all(|run| run.marks.has(MarkKind::Bold))
    };
    at(&view, cx, cells(&[0, 1], &[1, 2]));
    keys(cx, "secondary-b");
    for (r, c) in [(0, 1), (0, 2), (1, 1), (1, 2)] {
        assert!(bold(&view, cx, r, c), "{r}.{c} is bold");
    }
    assert!(!bold(&view, cx, 0, 0) && !bold(&view, cx, 2, 1), "only the selected cells");
    // Again, it is taken away.
    keys(cx, "secondary-b");
    assert!(!bold(&view, cx, 0, 1));
    keys(cx, "secondary-b");
    edit(&view, cx, |s, cx| s.undo(cx));
    for (r, c) in [(0, 1), (0, 2), (1, 1), (1, 2)] {
        assert!(!bold(&view, cx, r, c), "{r}.{c}: one undo step takes it all back");
    }
    assert_eq!(selection(&view, cx), cells(&[0, 1], &[1, 2]));
}

#[ui::test]
fn tab_and_shift_tab_with_cells_selected_go_to_the_next_and_previous_cell(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 3, false)));
    at(&view, cx, Selection::cell(TABLE, key(1, 1)));
    keys(cx, "tab");
    assert_eq!(selection(&view, cx), caret(key(1, 2), 3));
    at(&view, cx, cells(&[0, 1], &[0, 1]));
    keys(cx, "shift-tab");
    assert_eq!(selection(&view, cx), caret(key(1, 0), 3), "before the head cell");
}

#[ui::test]
fn select_all_takes_the_cells_text_then_every_cell_then_the_document(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(2, 2, false)));
    at(&view, cx, caret(key(1, 0), 1));
    keys(cx, "secondary-a");
    assert_eq!(selection(&view, cx), Selection::cell_range(TABLE, key(1, 0), 0, 3));
    keys(cx, "secondary-a");
    assert_eq!(selection(&view, cx), cells(&[0, 1], &[0, 1]));
    keys(cx, "secondary-a");
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![TABLE, AFTER]));
}

#[ui::test]
fn commands_on_whole_blocks_do_nothing_with_cells_selected(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(2, 2, false)));
    let order = |view: &Entity<EditorView>, cx: &mut VisualTestContext| -> Vec<BlockId> {
        view.read_with(cx, |view, cx| view.state().read(cx).snapshot().root().to_vec())
    };
    let before = order(&view, cx);
    at(&view, cx, cells(&[0], &[0, 1]));
    keys(cx, "alt-shift-down tab shift-tab secondary-alt-1");
    assert_eq!(order(&view, cx), before, "the table did not move");
    let kind = view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        doc.get(TABLE).map(|block| block.kind.as_str().to_owned())
    });
    assert_eq!(kind.as_deref(), Some("table"), "nor was it turned into a heading");
    assert_eq!(text(&view, cx, key(0, 0)), "0.0");
}

#[ui::test]
fn row_and_column_menus_work_from_the_keyboard(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 3, false)));
    at(&view, cx, caret(key(1, 1), 1));
    keys(cx, "secondary-alt-r");
    assert_eq!(selection(&view, cx), cells(&[1], &[0, 1, 2]));
    keys(cx, "enter");
    assert_eq!(table_of(&view, cx).rows().len(), 4);

    at(&view, cx, cells(&[1], &[2, 1]));
    keys(cx, "secondary-alt-c");
    let table = table_of(&view, cx);
    let Selection::Cells { rows, columns, .. } = selection(&view, cx) else { panic!() };
    assert_eq!(rows, table.rows());
    assert_eq!(columns, vec![col(2), col(1)]);
    keys(cx, "escape");
    assert_eq!(table_of(&view, cx).columns().len(), 3);
    at(&view, cx, caret(key(1, 1), 1));
    keys(cx, "secondary-alt-c down enter");
    assert_eq!(table_of(&view, cx).columns().len(), 4);
}
