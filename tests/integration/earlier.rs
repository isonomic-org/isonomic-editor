// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tables and the store of 1.0.0-rc.1, which knows no tables (B42): it
//! takes in their updates, keeps them whole, and sends back edits a
//! table-aware replica merges with no loss.

use std::sync::Arc;

use earlier_model as old;
use editor_model::{
    BlockDraft, BlockId, BlockSchema, CellKey, ChildPolicy, Column, ColumnId, ContentKind,
    InlineText, Intent, Op, Registry, RowId, Table, TableDraft, Transaction,
};
use editor_store::Store;

const TABLE: BlockId = BlockId(3);

fn registry() -> Arc<Registry> {
    let mut registry = editor_blocks::standard_registry();
    registry.register(BlockSchema::new("table", ContentKind::Table, ChildPolicy::None)).unwrap();
    Arc::new(registry)
}

fn earlier_registry() -> Arc<old::Registry> {
    let mut registry = old::Registry::new();
    let schema =
        old::BlockSchema::new("paragraph", old::ContentKind::Inline, old::ChildPolicy::Any);
    registry.register(schema);
    Arc::new(registry)
}

fn key(r: u128, c: u128) -> CellKey {
    CellKey::new(RowId(r), ColumnId(c))
}

fn tx(ops: Vec<Op>) -> Transaction {
    Transaction { ops, selection: None, intent: Intent::Command }
}

/// A table of two by two and a paragraph after it.
fn aware() -> Store {
    let mut store = Store::new(registry(), 1);
    let mut draft = TableDraft::new(
        vec![RowId(1), RowId(2)],
        vec![Column::new(ColumnId(1)), Column::new(ColumnId(2))],
    );
    draft =
        draft.cell(key(1, 1), InlineText::plain("one")).cell(key(2, 2), InlineText::plain("four"));
    let table = BlockDraft::new(TABLE, "table").table(draft);
    let after = BlockDraft::new(BlockId(4), "paragraph").text(InlineText::plain("after"));
    let ops = vec![
        Op::InsertBlock { parent: None, index: 0, block: table },
        Op::InsertBlock { parent: None, index: 1, block: after },
    ];
    store.apply(&tx(ops), None).unwrap();
    store
}

fn table(store: &Store) -> Table {
    store.snapshot().get(TABLE).and_then(|b| b.content.table().cloned()).expect("a table")
}

fn send_to_earlier(from: &Store, to: &mut earlier_store::Store) {
    to.import(&from.export_since(&to.version()).unwrap()).unwrap();
}

fn send_from_earlier(from: &earlier_store::Store, to: &mut Store) {
    to.import(&from.export_since(&to.version()).unwrap()).unwrap();
}

#[test]
fn an_earlier_store_keeps_a_table_whole_and_writes_it_back_unchanged() {
    let mut store = aware();
    let mut earlier = earlier_store::Store::new(earlier_registry(), 2);
    send_to_earlier(&store, &mut earlier);
    // It sees a block it does not know, and edits the paragraph after it.
    assert_eq!(earlier.snapshot().len(), 2);
    let edit = old::Op::ReplaceText {
        id: old::BlockId(4),
        range: 0..0,
        with: old::InlineText::plain("still "),
    };
    let edit = old::Transaction { ops: vec![edit], selection: None, intent: old::Intent::Typing };
    earlier.apply(&edit, None).unwrap();
    let saved = earlier.export_snapshot().unwrap();
    let mut reopened = Store::open(registry(), 3, &saved).unwrap();
    reopened.read_all();
    assert_eq!(reopened.snapshot().get(TABLE), store.snapshot().get(TABLE));
    send_from_earlier(&earlier, &mut store);
    assert_eq!(table(&store).cell(key(2, 2)).map(|t| t.text().to_owned()), Some("four".into()));
    assert_eq!(store.snapshot().get(BlockId(4)).unwrap().content.text(), "still after");
    assert_eq!(reopened.snapshot().get(TABLE), store.snapshot().get(TABLE));
}

#[test]
fn a_table_removed_and_brought_back_by_an_earlier_store_shows_what_was_typed() {
    let mut store = aware();
    let mut earlier = earlier_store::Store::new(earlier_registry(), 2);
    send_to_earlier(&store, &mut earlier);
    let remove = old::Op::RemoveBlock { id: old::BlockId(TABLE.0) };
    let remove =
        old::Transaction { ops: vec![remove], selection: None, intent: old::Intent::Command };
    earlier.apply(&remove, None).unwrap();
    // Typed here while the table is removed there, and sent after the
    // removal was undone there.
    let typed = Op::ReplaceCellText {
        table: TABLE,
        cell: key(1, 2),
        range: 0..0,
        with: InlineText::plain("typed"),
    };
    store.apply(&tx(vec![typed]), None).unwrap();
    earlier.undo().unwrap();
    send_from_earlier(&earlier, &mut store);
    send_to_earlier(&store, &mut earlier);
    assert_eq!(table(&store).cell(key(1, 2)).map(|t| t.text().to_owned()), Some("typed".into()));
    let mut reopened = Store::open(registry(), 3, &earlier.export_snapshot().unwrap()).unwrap();
    reopened.read_all();
    assert_eq!(reopened.snapshot().get(TABLE), store.snapshot().get(TABLE));
}
