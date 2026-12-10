// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A text selection in a table cell is held by cell anchors: another
//! replica's typing in the cell and moves of its row carry it along,
//! as do local edits that say nothing of it, undo and redo; when its
//! row goes it moves to a cell that is left.

extern crate ui as gpui;

use std::sync::Arc;

use editor_gpui::EditorState;
use editor_model::{
    Affinity, BlockDraft, BlockId, BlockSchema, CellKey, ChildPolicy, Column, ColumnId,
    ContentKind, InlineText, Intent, Op, RowId, Selection, TableDraft, Transaction,
};
use editor_store::Store;
use ui::{AppContext as _, Entity, TestAppContext};

const TABLE: BlockId = BlockId(10);

fn key(row: u128, column: u128) -> CellKey {
    CellKey::new(RowId(100 + row), ColumnId(200 + column))
}

fn tx(ops: Vec<Op>) -> Transaction {
    Transaction { ops, selection: None, intent: Intent::Command }
}

/// A store whose table has three rows and two columns, each cell
/// holding "cell".
fn store() -> Store {
    let mut registry = editor_blocks::standard_registry();
    registry.register(BlockSchema::new("table", ContentKind::Table, ChildPolicy::None)).unwrap();
    let mut store = Store::new(Arc::new(registry), 1);
    let columns = (0..2).map(|c| Column::new(ColumnId(200 + c))).collect();
    let mut draft = TableDraft::new((0..3).map(|r| RowId(100 + r)).collect(), columns);
    for (r, c) in [(0, 0), (0, 1), (1, 0), (1, 1), (2, 0), (2, 1)] {
        draft = draft.cell(key(r, c), InlineText::plain("cell"));
    }
    let table = BlockDraft::new(TABLE, "table").table(draft);
    store.apply(&tx(vec![Op::InsertBlock { parent: None, index: 0, block: table }]), None).unwrap();
    store
}

fn in_cell(cell: CellKey, anchor: usize, head: usize) -> Selection {
    Selection::CellText { table: TABLE, cell, anchor, head, affinity: Affinity::After }
}

fn selection(state: &Entity<EditorState>, cx: &mut TestAppContext) -> Selection {
    state.read_with(cx, |state, _| state.selection().clone())
}

/// Runs `ops` on `other` and merges what it made into `state`.
fn from_other(
    state: &Entity<EditorState>,
    other: &mut Store,
    ops: Vec<Op>,
    cx: &mut TestAppContext,
) {
    let version = state.read_with(cx, |state, _| state.store().version());
    other.apply(&tx(ops), None).unwrap();
    let updates = other.export_since(&version).unwrap();
    state.update(cx, |state, cx| state.merge(&updates, cx)).expect("merges");
}

#[ui::test]
fn a_cell_selection_follows_remote_typing_and_row_moves(cx: &mut TestAppContext) {
    let store = store();
    let bytes = store.export_snapshot().unwrap();
    let mut other = Store::open(store.snapshot().registry().clone(), 2, &bytes).unwrap();
    let state = cx.new(|_| EditorState::over(store));
    state.update(cx, |state, cx| state.select(in_cell(key(1, 0), 1, 3), cx));
    assert_eq!(selection(&state, cx), in_cell(key(1, 0), 1, 3));

    let typed = Op::ReplaceCellText {
        table: TABLE,
        cell: key(1, 0),
        range: 0..0,
        with: InlineText::plain(">>"),
    };
    let moved = Op::MoveRow { table: TABLE, row: RowId(101), index: 2 };
    let above = Op::InsertRow { table: TABLE, index: 0, row: RowId(109) };
    from_other(&state, &mut other, vec![typed, moved, above], cx);
    assert_eq!(selection(&state, cx), in_cell(key(1, 0), 3, 5));

    // Its row removed elsewhere, the selection goes to a cell that is
    // left.
    from_other(&state, &mut other, vec![Op::RemoveRow { table: TABLE, row: RowId(101) }], cx);
    let left = selection(&state, cx);
    assert_eq!(left.table(), Some(TABLE));
    assert!(!matches!(left, Selection::CellText { cell, .. } if cell == key(1, 0)), "{left:?}");
}

fn typed(cell: CellKey, at: usize, text: &str) -> Op {
    Op::ReplaceCellText { table: TABLE, cell, range: at..at, with: InlineText::plain(text) }
}

#[ui::test]
fn a_cell_selection_follows_local_edits_that_say_nothing_of_it(cx: &mut TestAppContext) {
    let state = cx.new(|_| EditorState::over(store()));
    state.update(cx, |state, cx| state.select(in_cell(key(1, 0), 1, 3), cx));
    let ops = vec![
        typed(key(1, 0), 0, ">>"),
        typed(key(0, 0), 0, "other cell"),
        Op::InsertRow { table: TABLE, index: 0, row: RowId(109) },
    ];
    assert!(state.update(cx, |state, cx| state.apply(tx(ops), cx)));
    assert_eq!(selection(&state, cx), in_cell(key(1, 0), 3, 5));
    // Text taken out before it pulls it back.
    let cut = Op::ReplaceCellText {
        table: TABLE,
        cell: key(1, 0),
        range: 0..2,
        with: InlineText::plain(""),
    };
    assert!(state.update(cx, |state, cx| state.apply(tx(vec![cut]), cx)));
    assert_eq!(selection(&state, cx), in_cell(key(1, 0), 1, 3));
}

#[ui::test]
fn undo_and_redo_keep_a_cell_selection_on_its_text(cx: &mut TestAppContext) {
    let state = cx.new(|_| EditorState::over(store()));
    state.update(cx, |state, cx| state.select(in_cell(key(2, 1), 0, 4), cx));
    assert!(state.update(cx, |state, cx| state.apply(tx(vec![typed(key(2, 1), 4, "!")]), cx)));
    // Text typed right at an end moves it on.
    assert_eq!(selection(&state, cx), in_cell(key(2, 1), 0, 5));
    state.update(cx, |state, cx| state.undo(cx));
    let text = |state: &Entity<EditorState>, cx: &mut TestAppContext| {
        state.read_with(cx, |state, _| {
            let doc = state.store().snapshot();
            let table = doc.get(TABLE).unwrap().content.table().unwrap();
            table.cell(key(2, 1)).map_or(String::new(), |t| t.text().to_owned())
        })
    };
    assert_eq!(text(&state, cx), "cell");
    // Undo puts back the selection from before the step.
    assert_eq!(selection(&state, cx), in_cell(key(2, 1), 0, 4));
    state.update(cx, |state, cx| state.redo(cx));
    assert_eq!(text(&state, cx), "cell!");
    // Redo keeps the cell selection in its cell.
    assert_eq!(selection(&state, cx), in_cell(key(2, 1), 0, 4));
}

#[ui::test]
fn a_held_back_cell_comes_in_under_a_selection_elsewhere(cx: &mut TestAppContext) {
    let full = store();
    let bytes = full.export_snapshot().unwrap();
    let limits = editor_model::Limits { table_cells: 4, ..editor_model::Limits::DEFAULT };
    let registry = full.snapshot().registry().clone();
    let held = Store::open_with_limits(registry.clone(), 2, &bytes, limits).unwrap();
    let mut other = Store::open(registry, 3, &bytes).unwrap();
    let state = cx.new(|_| EditorState::over(held));
    let is_held = |state: &Entity<EditorState>, cx: &mut TestAppContext| {
        state.read_with(cx, |state, _| {
            let doc = state.store().snapshot();
            doc.get(TABLE).unwrap().content.table().unwrap().held_back(key(2, 0))
        })
    };
    assert!(is_held(&state, cx));
    state.update(cx, |state, cx| state.select(in_cell(key(1, 1), 1, 3), cx));
    // Another replica empties a cell, which makes room: the held-back
    // cell comes in and the selection stays where it was.
    let emptied = Op::ReplaceCellText {
        table: TABLE,
        cell: key(0, 0),
        range: 0..4,
        with: InlineText::plain(""),
    };
    from_other(&state, &mut other, vec![emptied], cx);
    assert!(!is_held(&state, cx));
    assert_eq!(selection(&state, cx), in_cell(key(1, 1), 1, 3));
}
