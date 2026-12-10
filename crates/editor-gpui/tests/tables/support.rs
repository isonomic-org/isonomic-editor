// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tables to open and the things a test reads from them.
#![allow(dead_code)]

use std::sync::Arc;

use editor_gpui::{EditorState, EditorView, ProjectionCounts};
use editor_model::{
    BlockDraft, BlockId, CellKey, Column, ColumnId, InlineText, Intent, Op, PropValue, RowId,
    Selection, Table, TableDraft, Transaction, kinds,
};
use editor_store::Store;
use ui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};

use crate::common::settle;

pub const TABLE: BlockId = BlockId(10);
pub const AFTER: BlockId = BlockId(11);

pub fn row(n: u128) -> RowId {
    RowId(1_000 + n)
}

pub fn col(n: u128) -> ColumnId {
    ColumnId(100_000 + n)
}

pub fn key(r: u128, c: u128) -> CellKey {
    CellKey::new(row(r), col(c))
}

pub fn tx(ops: Vec<Op>) -> Transaction {
    Transaction { ops, selection: None, intent: Intent::Command }
}

/// A store holding a table of `rows` by `columns`, every cell holding
/// "row.column", and a paragraph after it.
pub fn store_with(rows: u128, columns: u128, header: bool) -> Store {
    store_of(rows, columns, columns, header)
}

/// As [`store_with`], with only the first `filled` columns holding text.
pub fn store_filled(rows: u128, columns: u128, filled: u128) -> Store {
    store_of(rows, columns, filled, false)
}

fn store_of(rows: u128, columns: u128, filled: u128, header: bool) -> Store {
    let registry = Arc::new(editor_blocks::standard_registry());
    let mut store = Store::new(registry, 1);
    let mut draft = TableDraft::new(
        (0..rows).map(row).collect(),
        (0..columns).map(|c| Column::new(col(c))).collect(),
    );
    for r in 0..rows {
        for c in 0..columns.min(filled) {
            draft = draft.cell(key(r, c), InlineText::plain(&format!("{r}.{c}")));
        }
    }
    let mut table = BlockDraft::new(TABLE, "table").table(draft);
    if header {
        table = table.prop(editor_blocks::table::HEADER_ROW, PropValue::Bool(true));
    }
    let after = BlockDraft::new(AFTER, kinds::PARAGRAPH).text(InlineText::plain("after"));
    let ops = vec![
        Op::InsertBlock { parent: None, index: 0, block: table },
        Op::InsertBlock { parent: None, index: 1, block: after },
    ];
    store.apply(&tx(ops), None).unwrap();
    store
}

/// An editor over `state` in a headless window, one frame drawn.
pub fn show(
    cx: &mut TestAppContext,
    state: impl FnOnce() -> EditorState + 'static,
) -> (Entity<EditorView>, &mut VisualTestContext) {
    show_with(cx, state, false)
}

/// As [`show`], with the background read of cells held back.
pub fn show_held(
    cx: &mut TestAppContext,
    state: impl FnOnce() -> EditorState + 'static,
) -> (Entity<EditorView>, &mut VisualTestContext) {
    show_with(cx, state, true)
}

fn show_with(
    cx: &mut TestAppContext,
    state: impl FnOnce() -> EditorState + 'static,
    held: bool,
) -> (Entity<EditorView>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        editor_gpui::init(cx);
    });
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|_| state());
        let mut view = EditorView::new(state, cx);
        view.hold_background_reads(held, cx);
        let focus = view.focus_handle(cx);
        window.focus(&focus, cx);
        view
    });
    settle(vcx);
    (view, vcx)
}

/// Lets the background read go on, one slice a frame, and draws until it
/// is done; how many frames it took.
pub fn read_through(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> usize {
    view.update(cx, |view, cx| view.hold_background_reads(false, cx));
    let mut frames = 0;
    while view.read_with(cx, |view, cx| view.reading_cells(cx)) {
        settle(cx);
        frames += 1;
        assert!(frames < 10_000, "the background read ends");
    }
    frames
}

pub fn counts(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> ProjectionCounts {
    view.read_with(cx, |view, _| view.projection_counts())
}

pub fn edit(
    view: &Entity<EditorView>,
    cx: &mut VisualTestContext,
    act: impl FnOnce(&mut EditorState, &mut ui::Context<EditorState>),
) {
    view.update(cx, |view, cx| view.state().update(cx, act));
    settle(cx);
}

pub fn selection(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Selection {
    view.read_with(cx, |view, cx| view.state().read(cx).selection().clone())
}

pub fn table_of(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Table {
    view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        doc.get(TABLE).and_then(|block| block.content.table()).cloned().unwrap()
    })
}

pub fn text(view: &Entity<EditorView>, cx: &mut VisualTestContext, cell: CellKey) -> String {
    table_of(view, cx).cell(cell).map_or(String::new(), |text| text.text().to_owned())
}

/// The rows of the table whose cells are not read yet.
pub fn pending_rows(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> usize {
    let rows = table_of(view, cx).rows().to_vec();
    view.read_with(cx, |view, cx| {
        let store = view.state().read(cx).store();
        rows.iter().filter(|row| store.row_pending(TABLE, **row)).count()
    })
}

pub const BEFORE: BlockId = BlockId(9);

/// As [`store_with`], with a paragraph "before" ahead of the table.
pub fn store_between(rows: u128, columns: u128) -> Store {
    let mut store = store_with(rows, columns, false);
    let before = BlockDraft::new(BEFORE, kinds::PARAGRAPH).text(InlineText::plain("before"));
    let op = Op::InsertBlock { parent: None, index: 0, block: before };
    store.apply(&tx(vec![op]), None).unwrap();
    store
}

pub fn can_undo(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |view, cx| view.state().read(cx).can_undo())
}
