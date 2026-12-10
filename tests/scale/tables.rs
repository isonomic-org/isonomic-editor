// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The widest table there may be: 10,000 rows by 200 columns, filled to
//! the table's cell limit (B35, B38). It opens, takes edits and saves.

use std::sync::Arc;

use editor_commands as cmd;
use editor_model::{
    BlockDraft, BlockId, CellKey, Column, ColumnId, Document, IdSource as _, InlineText, Intent,
    Limits, Op, RowId, Selection, Table, TableDraft, Transaction, kinds,
};
use editor_qa::{Session, assert_valid, fingerprint};
use editor_store::Store;

const ROWS: u128 = 10_000;
const COLUMNS: u128 = 200;
/// Columns filled in every row: five reach the table's 50,000 cells.
const FILLED: u128 = 5;

fn row(n: u128) -> RowId {
    RowId(1 + n)
}

fn col(n: u128) -> ColumnId {
    ColumnId(1_000_000 + n)
}

fn key(r: u128, c: u128) -> CellKey {
    CellKey::new(row(r), col(c))
}

fn table_of(doc: &Document, id: BlockId) -> Table {
    doc.get(id).and_then(|block| block.content.table()).cloned().expect("a table")
}

/// A session holding the table after its first paragraph.
fn widest() -> (Session, BlockId) {
    let mut session = Session::new(1);
    let id = session.store.ids().next_id();
    let mut draft = TableDraft::new(
        (0..ROWS).map(row).collect(),
        (0..COLUMNS).map(|c| Column::new(col(c))).collect(),
    );
    for r in 0..ROWS {
        for c in 0..FILLED {
            draft = draft.cell(key(r, c), InlineText::plain(&format!("{r}.{c}")));
        }
    }
    let block = BlockDraft::new(id, kinds::TABLE).table(draft);
    let tx =
        Transaction::new(Intent::Command).op(Op::InsertBlock { parent: None, index: 1, block });
    session.store.apply_unrecorded(&tx).expect("the table fits the limits");
    (session, id)
}

/// Bytes saved and opened again, every cell read.
fn reopen(store: &Store, replica: u64) -> Store {
    let bytes = store.export_snapshot().expect("export");
    let registry = Arc::new(editor_blocks::standard_registry());
    let mut store = Store::open(registry, replica, &bytes).expect("open");
    store.read_all();
    store
}

#[test]
#[ignore = "large: 10,000 by 200 cells; run with --test scale -- --ignored"]
fn the_widest_table_at_the_cell_limit_opens_edits_and_saves() {
    let (mut session, id) = widest();
    let limits = Limits::default();
    let doc = session.doc();
    let table = table_of(&doc, id);
    assert_eq!((table.rows().len(), table.columns().len()), (10_000, 200));
    assert_eq!(table.filled(), limits.table_cells, "at the table's cell limit");
    assert_valid(&doc, "built");

    // Opening the saved bytes reads no cell until asked (B36).
    let bytes = session.store.export_snapshot().unwrap();
    let registry = Arc::new(editor_blocks::standard_registry());
    let mut opened = Store::open(registry, 2, &bytes).unwrap();
    assert!(opened.pending(), "cells are read after opening");
    opened.read_all();
    assert_eq!(fingerprint(&opened.snapshot()), fingerprint(&doc));

    // Typing in a filled cell, far down and far right of the first.
    session.selection = Selection::cell_caret(id, key(9_999, 4), 0);
    session.type_text("typed ");
    // An empty cell takes no text at the limit; the whole edit is refused.
    let before = fingerprint(&session.doc());
    session.selection = Selection::cell_caret(id, key(5_000, 150), 0);
    session.type_text("no room");
    assert_eq!(fingerprint(&session.doc()), before, "refused at the cell limit");
    // Clearing a cell makes room for one more.
    let doc = session.doc();
    assert!(session.run(cmd::table_clear(&doc, &session.selection, id, &[row(0).0], &[col(0).0])));
    session.selection = Selection::cell_caret(id, key(5_000, 150), 0);
    session.type_text("room made");
    // A width on the last column, and the last row moved to the top.
    let doc = session.doc();
    let width = Some(Some(24.));
    let tx = cmd::table_set_column(&doc, &session.selection, id, &[col(199).0], width, None);
    assert!(session.run(tx));
    let doc = session.doc();
    let to = cmd::MoveTo::Index(0);
    let tx =
        cmd::table_move_lines(&doc, &session.selection, id, cmd::Axis::Rows, &[row(9_999).0], to);
    assert!(session.run(tx));
    // Rows and columns are at their limits too: neither takes another.
    let doc = session.doc();
    let ids = session.store.ids();
    let (rows, side) = (cmd::Axis::Rows, cmd::Side::After);
    assert!(
        cmd::table_insert_lines(&doc, &session.selection, id, rows, None, side, 1, ids)
            .is_none_or(|tx| session.store.apply(&tx, None).is_err())
    );

    let doc = session.doc();
    assert_valid(&doc, "edited");
    let table = table_of(&doc, id);
    assert_eq!(table.rows()[0], row(9_999));
    assert_eq!(table.cell(key(9_999, 4)).unwrap().text(), "typed 9999.4");
    assert_eq!(table.cell(key(5_000, 150)).unwrap().text(), "room made");
    assert!(table.cell(key(0, 0)).is_none());
    assert_eq!(table.columns()[199].width, Some(24.));
    assert_eq!(table.filled(), limits.table_cells);

    // Saved: the store's bytes and canonical JSON both read back the same.
    let saved = reopen(&session.store, 3);
    assert_eq!(fingerprint(&saved.snapshot()), fingerprint(&doc));
    let json = editor_formats::to_json_string(&doc);
    let read = editor_formats::from_json(&json, editor_qa::registry(), limits).unwrap();
    assert_eq!(table_of(&read, id), table, "the table survives canonical JSON");

    // Each edit is one undo step, back to the table as built.
    for _ in 0..5 {
        assert!(session.undo());
    }
    let doc = session.doc();
    let table = table_of(&doc, id);
    assert_eq!(table.cell(key(0, 0)).unwrap().text(), "0.0");
    assert_eq!(table.rows()[0], row(0));
}
