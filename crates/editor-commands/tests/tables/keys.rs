// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The keys of a table: Tab, Shift-Tab and Enter, the arrows at a
//! cell's edge and around the table, Shift with an arrow, and the
//! arrows with cells selected.

use editor_commands::*;
use editor_model::*;

use crate::support::TABLE;
use crate::support::*;

#[test]
fn tab_goes_to_the_end_of_the_next_cell_then_down() {
    let doc = doc();
    let tx = table_next_cell(&doc, &caret(key(0, 0), 0), &mut ids()).unwrap();
    assert!(tx.ops.is_empty());
    assert_eq!(tx.selection, Some(caret(key(0, 1), 3)));
    let tx = table_next_cell(&doc, &caret(key(0, 2), 1), &mut ids()).unwrap();
    assert_eq!(tx.selection, Some(caret(key(1, 0), 3)), "the next row's first cell");
    let tx = table_next_cell(&doc, &cells(&[0], &[0, 1]), &mut ids()).unwrap();
    assert_eq!(tx.selection, Some(caret(key(0, 2), 3)), "from the head of selected cells");
}

#[test]
fn tab_in_the_last_cell_adds_a_row() {
    let doc = doc();
    let tx = table_next_cell(&doc, &caret(key(2, 2), 3), &mut ids()).unwrap();
    let [Op::InsertRow { index: 3, row: new, .. }] = tx.ops[..] else { panic!("{tx:?}") };
    assert_eq!(tx.selection, Some(caret(CellKey::new(new, col(0)), 0)));
    assert_eq!(table(&after(&doc, &tx)).rows().len(), 4);
    let limits = Limits { table_rows: 3, ..Limits::default() };
    let full = doc_with_limits(draft(3, 3), limits);
    assert_eq!(table_next_cell(&full, &caret(key(2, 2), 3), &mut ids()), None, "at the limit");
}

#[test]
fn shift_tab_goes_to_the_end_of_the_cell_before() {
    let doc = doc();
    let tx = table_previous_cell(&doc, &caret(key(1, 0), 0)).unwrap();
    assert_eq!(tx.selection, Some(caret(key(0, 2), 3)));
    assert_eq!(table_previous_cell(&doc, &caret(key(0, 0), 2)), None, "the first cell");
}

#[test]
fn enter_goes_to_the_cell_below() {
    let doc = doc();
    let tx = split_block(&doc, &caret(key(0, 1), 0), &mut ids()).unwrap();
    assert!(tx.ops.is_empty());
    assert_eq!(tx.selection, Some(caret(key(1, 1), 3)));
}

#[test]
fn enter_in_a_last_row_with_text_adds_a_row() {
    let doc = doc();
    let tx = table_cell_below(&doc, &caret(key(2, 1), 0), &mut ids()).unwrap();
    let [Op::InsertRow { row: new, .. }] = tx.ops[..] else { panic!("{tx:?}") };
    assert_eq!(tx.selection, Some(caret(CellKey::new(new, col(1)), 0)), "the same column");
}

#[test]
fn enter_in_an_empty_last_row_leaves_the_table() {
    let mut doc = doc();
    doc.apply(&Op::InsertRow { table: TABLE, index: 3, row: row(3) }).unwrap();
    let tx = table_cell_below(&doc, &caret(key(3, 1), 0), &mut ids()).unwrap();
    assert_eq!(tx.ops, vec![Op::RemoveRow { table: TABLE, row: row(3) }]);
    assert_eq!(tx.selection, Some(Selection::caret(AFTER, 0)));
    // With no text after the table, a paragraph is made for the caret.
    let mut divided = doc.clone();
    let divider = BlockDraft::new(BlockId(4), kinds::DIVIDER);
    divided.apply(&Op::InsertBlock { parent: None, index: 2, block: divider }).unwrap();
    let tx = table_cell_below(&divided, &caret(key(3, 0), 0), &mut ids()).unwrap();
    let moved = after(&divided, &tx);
    let Some(Selection::Text { head, .. }) = tx.selection else { panic!("{tx:?}") };
    assert_eq!(moved.root()[2], head.block);
    assert!(moved.get(head.block).unwrap().kind.is(kinds::PARAGRAPH));
}

#[test]
fn enter_in_the_only_row_adds_a_row_even_when_it_is_empty() {
    let doc = doc_of(TableDraft::new(vec![row(0)], vec![Column::new(col(0))]));
    let tx = table_cell_below(&doc, &caret(key(0, 0), 0), &mut ids()).unwrap();
    assert!(matches!(tx.ops[..], [Op::InsertRow { .. }]));
}

#[test]
fn enter_with_cells_selected_puts_the_caret_at_the_end_of_the_head_cell() {
    let doc = doc();
    let tx = split_block(&doc, &cells(&[0, 1], &[0, 2]), &mut ids()).unwrap();
    assert!(tx.ops.is_empty());
    assert_eq!(tx.selection, Some(caret(key(1, 2), 3)));
}

#[test]
fn left_and_right_leave_a_cell_only_at_its_edges() {
    let doc = doc();
    assert_eq!(table_leave_cell(&doc, &caret(key(1, 1), 1), Toward::Left), None);
    assert_eq!(table_leave_cell(&doc, &caret(key(1, 1), 1), Toward::Right), None);
    let left = table_leave_cell(&doc, &caret(key(1, 0), 0), Toward::Left);
    assert_eq!(left, Some(caret(key(0, 2), 3)), "the end of the cell before");
    let right = table_leave_cell(&doc, &caret(key(1, 2), 3), Toward::Right);
    assert_eq!(right, Some(caret(key(2, 0), 0)), "the start of the next");
}

#[test]
fn the_arrows_leave_the_table_at_its_edges() {
    let doc = doc();
    let left = table_leave_cell(&doc, &caret(key(0, 0), 0), Toward::Left);
    assert_eq!(left, Some(Selection::caret(BEFORE, 6)));
    let up = table_leave_cell(&doc, &caret(key(0, 2), 1), Toward::Up);
    assert_eq!(up, Some(Selection::caret(BEFORE, 6)));
    let right = table_leave_cell(&doc, &caret(key(2, 2), 3), Toward::Right);
    assert_eq!(right, Some(Selection::caret(AFTER, 0)));
    let down = table_leave_cell(&doc, &caret(key(2, 0), 0), Toward::Down);
    assert_eq!(down, Some(Selection::caret(AFTER, 0)));
    assert_eq!(
        table_leave_cell(&doc, &caret(key(0, 1), 1), Toward::Down),
        Some(caret(key(1, 1), 0))
    );
    assert_eq!(table_leave_cell(&doc, &caret(key(1, 1), 1), Toward::Up), Some(caret(key(0, 1), 3)));
}

#[test]
fn the_arrows_reach_into_a_table() {
    let doc = doc();
    assert_eq!(table_enter(&doc, TABLE, Toward::Right), Some(caret(key(0, 0), 0)));
    assert_eq!(table_enter(&doc, TABLE, Toward::Down), Some(caret(key(0, 0), 0)));
    assert_eq!(table_enter(&doc, TABLE, Toward::Left), Some(caret(key(2, 2), 3)));
    assert_eq!(table_enter(&doc, TABLE, Toward::Up), Some(caret(key(2, 0), 3)));
    assert_eq!(table_enter(&doc, BEFORE, Toward::Up), None);
}

#[test]
fn shift_with_an_arrow_turns_into_cells_where_the_caret_would_leave() {
    let doc = doc();
    assert_eq!(table_extend_cells(&doc, &caret(key(1, 1), 1), Toward::Right), None);
    let two = table_extend_cells(&doc, &caret(key(1, 1), 3), Toward::Right).unwrap();
    assert_eq!(two, cells(&[1], &[1, 2]));
    let range = Selection::cell_range(TABLE, key(1, 1), 3, 0);
    assert_eq!(table_extend_cells(&doc, &range, Toward::Left), Some(cells(&[1], &[1, 0])));
    let grown = table_extend_cells(&doc, &two, Toward::Down).unwrap();
    assert_eq!(grown, cells(&[1, 2], &[1, 2]));
    let shrunk = table_extend_cells(&doc, &grown, Toward::Left).unwrap();
    assert_eq!(shrunk, cells(&[1, 2], &[1]));
    let past = table_extend_cells(&doc, &shrunk, Toward::Left).unwrap();
    assert_eq!(past, cells(&[1, 2], &[1, 0]), "past the anchor it grows the other way");
    assert_eq!(table_extend_cells(&doc, &grown, Toward::Down), None, "the table's edge");
    let wide = table_extend_cells(&doc, &cells(&[0], &[0]), Toward::Down).unwrap();
    let wider = table_extend_cells(&doc, &wide, Toward::Down).unwrap();
    assert_eq!(wider, cells(&[0, 1, 2], &[0]), "rows between in table order");
}

#[test]
fn the_arrows_with_cells_selected_step_to_the_next_cell() {
    let doc = doc();
    let from = cells(&[0, 1], &[0, 1]);
    assert_eq!(table_step_cells(&doc, &from, Toward::Right), Some(cells(&[1], &[2])));
    assert_eq!(table_step_cells(&doc, &from, Toward::Down), Some(cells(&[2], &[1])));
    assert_eq!(table_step_cells(&doc, &cells(&[0], &[0]), Toward::Up), None);
}

#[test]
fn keys_refuse_a_selection_outside_a_table() {
    let doc = doc();
    let text = Selection::caret(BEFORE, 0);
    assert_eq!(table_next_cell(&doc, &text, &mut ids()), None);
    assert_eq!(table_previous_cell(&doc, &text), None);
    assert_eq!(table_cell_below(&doc, &text, &mut ids()), None);
    assert_eq!(table_leave_cell(&doc, &text, Toward::Left), None);
    assert_eq!(table_extend_cells(&doc, &text, Toward::Left), None);
    let gone = Selection::cell_caret(TABLE, CellKey::new(RowId(5), col(0)), 0);
    assert_eq!(table_next_cell(&doc, &gone, &mut ids()), None);
}
