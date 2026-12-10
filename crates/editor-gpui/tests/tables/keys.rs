// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The keys of a table in the view (B37): Tab and Shift-Tab, Enter and
//! Shift-Enter, Left and Right in and out of cells, Up and Down by the
//! cell's lines and into the cell under the caret, and the arrows with
//! cells selected.

use editor_gpui::EditorState;
use editor_model::{CellKey, InlineText, Op, Selection};
use ui::{TestAppContext, VisualTestContext};

use crate::common::{keys, type_text};
use crate::support::*;

fn caret(cell: CellKey, offset: usize) -> Selection {
    Selection::cell_caret(TABLE, cell, offset)
}

fn at(view: &ui::Entity<editor_gpui::EditorView>, cx: &mut VisualTestContext, to: Selection) {
    edit(view, cx, |s, cx| s.select(to, cx));
}

#[ui::test]
fn tab_goes_through_the_cells_and_adds_a_row_after_the_last(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(2, 2, false)));
    at(&view, cx, caret(key(0, 0), 0));
    let undo = can_undo(&view, cx);
    keys(cx, "tab");
    assert_eq!(selection(&view, cx), caret(key(0, 1), 3), "the end of the next cell");
    keys(cx, "tab");
    assert_eq!(selection(&view, cx), caret(key(1, 0), 3), "then down");
    assert_eq!(can_undo(&view, cx), undo, "a move that only selects makes no undo step");
    keys(cx, "shift-tab");
    assert_eq!(selection(&view, cx), caret(key(0, 1), 3));
    at(&view, cx, caret(key(0, 0), 1));
    keys(cx, "shift-tab");
    assert_eq!(selection(&view, cx), caret(key(0, 0), 1), "nothing before the first cell");
    // From the last cell, a row is added, one undo step.
    at(&view, cx, caret(key(1, 1), 0));
    keys(cx, "tab");
    let table = table_of(&view, cx);
    assert_eq!(table.rows().len(), 3);
    let first = CellKey::new(table.rows()[2], col(0));
    assert_eq!(selection(&view, cx), caret(first, 0));
    assert_eq!(view.read_with(cx, |view, _| view.listed_count()), 3 + 1);
    edit(&view, cx, |s, cx| s.undo(cx));
    assert_eq!(table_of(&view, cx).rows().len(), 2);
    assert_eq!(selection(&view, cx), caret(key(1, 1), 0), "undo puts the caret back");
}

#[ui::test]
fn typing_in_two_cells_is_two_undo_steps(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(2, 2, false)));
    at(&view, cx, caret(key(0, 0), 3));
    type_text(cx, "ab");
    keys(cx, "tab");
    type_text(cx, "cd");
    assert_eq!(
        (text(&view, cx, key(0, 0)), text(&view, cx, key(0, 1))),
        ("0.0ab".into(), "0.1cd".into())
    );
    edit(&view, cx, |s, cx| s.undo(cx));
    assert_eq!(
        (text(&view, cx, key(0, 0)), text(&view, cx, key(0, 1))),
        ("0.0ab".into(), "0.1".into())
    );
    edit(&view, cx, |s, cx| s.undo(cx));
    assert_eq!(text(&view, cx, key(0, 0)), "0.0");
}

#[ui::test]
fn enter_goes_down_and_out_and_shift_enter_breaks_the_line(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(2, 2, false)));
    at(&view, cx, caret(key(0, 1), 0));
    keys(cx, "enter");
    assert_eq!(selection(&view, cx), caret(key(1, 1), 3), "the end of the cell below");
    // In the last row, which has text, Enter adds a row.
    keys(cx, "enter");
    let rows = table_of(&view, cx).rows().to_vec();
    assert_eq!(rows.len(), 3);
    assert_eq!(selection(&view, cx), caret(CellKey::new(rows[2], col(1)), 0));
    // Again in that empty last row: it goes, and the caret leaves the table.
    keys(cx, "enter");
    assert_eq!(table_of(&view, cx).rows().len(), 2);
    assert_eq!(selection(&view, cx), Selection::caret(AFTER, 0));
    // Shift-Enter is a line break in the cell.
    at(&view, cx, caret(key(0, 0), 1));
    keys(cx, "shift-enter");
    assert_eq!(text(&view, cx, key(0, 0)), "0\n.0");
    assert_eq!(selection(&view, cx), caret(key(0, 0), 2));
}

#[ui::test]
fn left_and_right_cross_cells_and_the_table_edges(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_between(2, 2)));
    at(&view, cx, caret(key(0, 1), 1));
    keys(cx, "left");
    assert_eq!(selection(&view, cx), caret(key(0, 1), 0), "a grapheme in the cell");
    keys(cx, "left");
    assert_eq!(selection(&view, cx), caret(key(0, 0), 3), "the end of the cell before");
    at(&view, cx, caret(key(0, 0), 0));
    keys(cx, "left");
    assert_eq!(selection(&view, cx), Selection::caret(BEFORE, 6), "out to the block before");
    keys(cx, "right");
    assert_eq!(selection(&view, cx), caret(key(0, 0), 0), "into the first cell");
    at(&view, cx, caret(key(0, 0), 3));
    keys(cx, "right");
    assert_eq!(selection(&view, cx), caret(key(0, 1), 0), "the start of the next cell");
    at(&view, cx, caret(key(1, 1), 3));
    keys(cx, "right");
    assert_eq!(selection(&view, cx), Selection::caret(AFTER, 0), "out to the block after");
    keys(cx, "left");
    assert_eq!(selection(&view, cx), caret(key(1, 1), 3), "into the last cell");
    // A range in a cell collapses to its end that way.
    at(&view, cx, Selection::cell_range(TABLE, key(1, 0), 1, 3));
    keys(cx, "left");
    assert_eq!(selection(&view, cx), caret(key(1, 0), 1));
    // Word motion and the edges stay in the cell's text.
    let words = Op::ReplaceCellText {
        table: TABLE,
        cell: key(1, 0),
        range: 0..3,
        with: InlineText::plain("one two"),
    };
    edit(&view, cx, |s, cx| assert!(s.apply(tx(vec![words]), cx)));
    at(&view, cx, caret(key(1, 0), 0));
    edit(&view, cx, |s, cx| s.move_by_word(true, false, cx));
    assert_eq!(selection(&view, cx), caret(key(1, 0), 3));
    edit(&view, cx, |s, cx| s.move_to_edge(true, false, cx));
    assert_eq!(selection(&view, cx), caret(key(1, 0), 7));
}

#[ui::test]
fn up_and_down_go_by_lines_and_cells_and_into_the_cell_below(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_between(3, 3)));
    at(&view, cx, caret(key(1, 2), 1));
    keys(cx, "up");
    assert_eq!(selection(&view, cx).table(), Some(TABLE));
    let Selection::CellText { cell, .. } = selection(&view, cx) else { panic!() };
    assert_eq!(cell, key(0, 2), "the cell above, same column");
    keys(cx, "up");
    let Selection::Text { head, .. } = selection(&view, cx) else {
        panic!("{:?}", selection(&view, cx))
    };
    assert_eq!(head.block, BEFORE, "out of the first row");
    keys(cx, "down");
    let Selection::CellText { cell, .. } = selection(&view, cx) else { panic!() };
    assert_eq!(cell.row, row(0), "into the first row");
    // The column under the caret: "before" is short, so its end sits
    // over the first column.
    assert_eq!(cell.column, col(0));
    at(&view, cx, caret(key(2, 1), 0));
    keys(cx, "down");
    let Selection::Text { head, .. } = selection(&view, cx) else { panic!() };
    assert_eq!(head.block, AFTER, "out of the last row, at the place across");
    keys(cx, "up");
    let Selection::CellText { cell, .. } = selection(&view, cx) else { panic!() };
    assert_eq!(cell, key(2, 0), "into the last row, under the caret");
    // A cell of two lines: Up from the second stays in the cell.
    let lines = Op::ReplaceCellText {
        table: TABLE,
        cell: key(1, 1),
        range: 0..3,
        with: InlineText::plain("ab\ncd"),
    };
    edit(&view, cx, |s, cx| assert!(s.apply(tx(vec![lines]), cx)));
    at(&view, cx, caret(key(1, 1), 5));
    keys(cx, "up");
    let Selection::CellText { cell, head, .. } = selection(&view, cx) else { panic!() };
    assert_eq!((cell, head <= 2), (key(1, 1), true), "the line above in the cell");
    keys(cx, "up");
    let Selection::CellText { cell, .. } = selection(&view, cx) else { panic!() };
    assert_eq!(cell, key(0, 1));
}

#[ui::test]
fn the_arrows_with_cells_selected_step_to_the_cell_beside(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 3, false)));
    at(&view, cx, Selection::cell(TABLE, key(1, 1)));
    keys(cx, "right");
    assert_eq!(selection(&view, cx), Selection::cell(TABLE, key(1, 2)));
    keys(cx, "down");
    assert_eq!(selection(&view, cx), Selection::cell(TABLE, key(2, 2)));
    keys(cx, "down");
    assert_eq!(selection(&view, cx), Selection::cell(TABLE, key(2, 2)), "stops at the edge");
    keys(cx, "left up");
    assert_eq!(selection(&view, cx), Selection::cell(TABLE, key(1, 1)));
    keys(cx, "enter");
    assert_eq!(selection(&view, cx), caret(key(1, 1), 3), "Enter puts the caret at its end");
}

/// A store holding only a table of `rows` by two columns, empty, with
/// `then` after it, or nothing.
fn alone(rows: u128, then: Option<&'static str>) -> impl FnOnce() -> EditorState {
    move || {
        let registry = std::sync::Arc::new(editor_blocks::standard_registry());
        let mut store = editor_store::Store::new(registry, 1);
        let columns = (0..2).map(|c| editor_model::Column::new(col(c))).collect();
        let draft = editor_model::TableDraft::new((0..rows).map(row).collect(), columns);
        let table = editor_model::BlockDraft::new(TABLE, "table").table(draft);
        let mut ops = vec![Op::InsertBlock { parent: None, index: 0, block: table }];
        if let Some(kind) = then {
            let block = editor_model::BlockDraft::new(AFTER, kind);
            ops.push(Op::InsertBlock { parent: None, index: 1, block });
        }
        store.apply(&tx(ops), None).unwrap();
        EditorState::over(store)
    }
}

#[ui::test]
fn enter_in_an_empty_only_row_adds_a_row(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, alone(1, None));
    at(&view, cx, caret(key(0, 1), 0));
    keys(cx, "enter");
    let rows = table_of(&view, cx).rows().to_vec();
    assert_eq!(rows.len(), 2, "the only row is never removed");
    assert_eq!(selection(&view, cx), caret(CellKey::new(rows[1], col(1)), 0));
}

#[ui::test]
fn enter_out_of_a_table_before_a_block_without_text_makes_a_paragraph(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, alone(2, Some(editor_model::kinds::DIVIDER)));
    at(&view, cx, caret(key(1, 0), 0));
    keys(cx, "enter");
    assert_eq!(table_of(&view, cx).rows().len(), 1, "the empty last row went");
    let doc = view.read_with(cx, |view, cx| view.state().read(cx).snapshot());
    let Selection::Text { head, .. } = selection(&view, cx) else { panic!() };
    assert_eq!(doc.root().to_vec(), vec![TABLE, head.block, AFTER], "a new paragraph between");
    assert!(doc.get(head.block).unwrap().kind.is(editor_model::kinds::PARAGRAPH));
    // One undo step takes back both.
    edit(&view, cx, |s, cx| s.undo(cx));
    let doc = view.read_with(cx, |view, cx| view.state().read(cx).snapshot());
    assert_eq!(doc.root().to_vec(), vec![TABLE, AFTER]);
    assert_eq!(table_of(&view, cx).rows().len(), 2);
}

#[ui::test]
fn the_arrows_stop_at_the_document_edges(cx: &mut TestAppContext) {
    // The table is the whole document: nothing before it, nothing after.
    let (view, cx) = show(cx, alone(2, None));
    at(&view, cx, caret(key(0, 0), 0));
    keys(cx, "left");
    assert_eq!(selection(&view, cx), caret(key(0, 0), 0), "nothing before the first cell");
    keys(cx, "up");
    assert_eq!(selection(&view, cx), caret(key(0, 0), 0), "nothing above the first row");
    at(&view, cx, caret(key(1, 1), 0));
    keys(cx, "right");
    assert_eq!(selection(&view, cx), caret(key(1, 1), 0), "nothing after the last cell");
    keys(cx, "down");
    assert_eq!(selection(&view, cx), caret(key(1, 1), 0), "nothing below the last row");
}

#[ui::test]
fn under_the_submit_policy_enter_in_a_cell_submits(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(2, 2, false)));
    edit(&view, cx, |s, _| s.set_submit_policy(editor_gpui::SubmitPolicy::Submit));
    at(&view, cx, caret(key(0, 0), 3));
    let submitted = std::rc::Rc::new(std::cell::Cell::new(0));
    let seen = submitted.clone();
    let state = view.read_with(cx, |view, _| view.state().clone());
    let _watch = cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &editor_gpui::EditorEvent, _| {
            if *event == editor_gpui::EditorEvent::Submitted {
                seen.set(seen.get() + 1);
            }
        })
    });
    keys(cx, "enter");
    assert_eq!(submitted.get(), 1);
    assert_eq!(selection(&view, cx), caret(key(0, 0), 3), "the caret stays");
    assert_eq!(table_of(&view, cx).rows().len(), 2, "no row added");
    keys(cx, "shift-enter");
    assert_eq!(text(&view, cx, key(0, 0)), "0.0\n", "Shift-Enter still breaks the line");
}
