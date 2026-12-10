// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A text selection in a table cell is held by cell anchors: another
//! replica's typing in the cell and moves of its row carry it along,
//! and when its row goes it moves to a cell that is left.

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
