// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Find and replace in cells: matches step through a table's cells in
//! its row and column order, between the blocks around it, and
//! replacing them is one transaction and one undo step.

use editor_commands::*;
use editor_model::*;
use editor_store::Store;

use crate::support::TABLE;
use crate::support::*;

fn cell(r: u128, c: u128) -> FoundIn {
    FoundIn::Cell { table: TABLE, cell: key(r, c) }
}

#[test]
fn find_steps_through_cells_in_row_order_between_the_blocks() {
    let doc = doc();
    let found = find_all(&doc, "1");
    let places: Vec<FoundIn> = found.iter().map(|(at, _)| *at).collect();
    assert_eq!(places, [cell(0, 1), cell(1, 0), cell(1, 1), cell(1, 1), cell(1, 2), cell(2, 1)]);
    assert_eq!(found[2].1, 0..1);
    assert_eq!(found[3].1, 2..3);
    // Blocks around the table come before and after its cells.
    let found = find_all(&doc, "e");
    assert_eq!(found.first(), Some(&(FoundIn::Block(BEFORE), 1..2)));
    assert_eq!(found.last(), Some(&(FoundIn::Block(AFTER), 3..4)));
    assert_eq!(found.len(), 3);
    // `find_text` keeps to the text of blocks.
    assert!(find_text(&doc, "1").is_empty());
    assert_eq!(find_text(&doc, "E").len(), 3);
}

#[test]
fn find_follows_the_tables_order_not_its_ids() {
    let mut doc = doc();
    doc.apply(&Op::MoveRow { table: TABLE, row: row(2), index: 0 }).unwrap();
    let first = doc.apply(&Op::MoveColumn { table: TABLE, column: col(2), index: 0 });
    first.unwrap();
    let found = find_all(&doc, "2.");
    let places: Vec<FoundIn> = found.iter().map(|(at, _)| *at).collect();
    assert_eq!(places, [cell(2, 2), cell(2, 0), cell(2, 1)]);
}

#[test]
fn find_passes_over_cells_of_removed_rows_and_columns() {
    let mut doc = doc();
    doc.apply(&Op::RemoveRow { table: TABLE, row: row(1) }).unwrap();
    doc.apply(&Op::RemoveColumn { table: TABLE, column: col(2) }).unwrap();
    let found = find_all(&doc, "1.");
    assert!(found.is_empty(), "{found:?}");
    assert_eq!(find_all(&doc, ".2"), []);
    assert_eq!(find_all(&doc, ".").len(), 4);
}

#[test]
fn a_selection_in_a_cell_is_found_as_its_range() {
    let doc = doc();
    let selection = Selection::cell_range(TABLE, key(1, 2), 3, 1);
    assert_eq!(selection_found(&doc, &selection), Some((cell(1, 2), 1..3)));
    let selection = Selection::range(AFTER, 1, 3);
    assert_eq!(selection_found(&doc, &selection), Some((FoundIn::Block(AFTER), 1..3)));
    assert_eq!(selection_found(&doc, &cells(&[0], &[0])), None);
}

#[test]
fn replacing_in_blocks_and_cells_is_one_transaction() {
    let mut draft = draft(2, 2);
    draft.cells[0].1 = InlineText::plain("eel");
    let doc = doc_of(draft);
    let found = find_all(&doc, "e");
    assert_eq!(found.len(), 5);
    let tx = replace_found(&doc, &found, "XY").expect("a transaction");
    let out = after(&doc, &tx);
    assert_eq!(out.get(BEFORE).unwrap().content.text(), "bXYforXY");
    assert_eq!(text(&out, key(0, 0)), "XYXYl");
    assert_eq!(out.get(AFTER).unwrap().content.text(), "aftXYr");
    // The caret ends after the last replacement, in the paragraph after.
    assert_eq!(tx.selection, Some(Selection::caret(AFTER, 5)));
    // Only cells: the caret ends in the last cell replaced.
    let found = find_all(&doc, ".");
    let tx = replace_found(&doc, &found, "-").expect("a transaction");
    assert!(tx.ops.iter().all(|op| matches!(op, Op::ReplaceCellText { .. })));
    let out = after(&doc, &tx);
    assert_eq!(text(&out, key(1, 1)), "1-1");
    assert_eq!(text(&out, key(0, 0)), "eel");
    assert_eq!(tx.selection, Some(caret(key(1, 1), 2)));
}

#[test]
fn a_replacement_in_a_cell_takes_the_marks_it_replaces() {
    let bold = Marks::default().with(Mark::Bold);
    let mut draft = draft(1, 1);
    draft.cells[0].1 = InlineText::styled("bold", bold.clone());
    let doc = doc_of(draft);
    let found = find_all(&doc, "OL");
    let tx = replace_found(&doc, &found, "ee").unwrap();
    let out = after(&doc, &tx);
    let cell = table(&out).cell(key(0, 0)).unwrap();
    assert_eq!(cell.text(), "beed");
    assert!(cell.runs().iter().all(|run| run.marks == bold));
}

#[test]
fn matches_that_no_longer_fit_are_not_replaced() {
    let doc = doc();
    let mut found = find_all(&doc, "1");
    found.push((cell(0, 0), 2..9));
    found.push((FoundIn::Cell { table: BEFORE, cell: key(0, 0) }, 0..1));
    let mut changed = doc.clone();
    changed.apply(&Op::RemoveColumn { table: TABLE, column: col(1) }).unwrap();
    let kept = replaceable_found(&changed, &found);
    let places: Vec<FoundIn> = kept.iter().map(|(at, _)| *at).collect();
    assert_eq!(places, [cell(1, 0), cell(1, 2)]);
    let all: usize = replaceable_found(&doc, &found).iter().map(|(_, r)| r.len()).sum();
    assert_eq!(all, 6);
    assert!(replace_found(&doc, &[(cell(0, 0), 2..9)], "x").is_none());
}

#[test]
fn replacing_every_match_in_cells_is_one_undo_step() {
    let mut store = Store::new(registry(), 9);
    let mut tx = Transaction::new(Intent::Command);
    tx.ops = doc().insert_ops();
    store.apply_unrecorded(&tx).expect("the first document");
    let before = store.snapshot();
    let found = find_all(&before, ".");
    assert_eq!(found.len(), 9);
    let tx = replace_found(&before, &found, " and ").unwrap();
    store.apply(&tx, None).unwrap();
    assert_eq!(text(&store.snapshot(), key(2, 1)), "2 and 1");
    assert!(store.undo().is_some());
    assert!(!store.can_undo(), "one step");
    assert_eq!(table(&store.snapshot()), table(&before));
}
