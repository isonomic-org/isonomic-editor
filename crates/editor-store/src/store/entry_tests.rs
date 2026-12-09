// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A cell's first edit whose write is refused after its entry was made:
//! the entry stays, the edit leaves nothing, and the step before it is
//! still the one undo takes back.

use std::sync::Arc;

use editor_model::{
    BlockDraft, BlockId, BlockSchema, CellKey, ChildPolicy, Column, ColumnId, ContentKind,
    InlineText, Intent, Op, Registry, RowId, TableDraft, Transaction, kinds,
};
use loro::LoroText;

use super::Store;

fn tx(ops: Vec<Op>) -> Transaction {
    Transaction { ops, selection: None, intent: Intent::Command }
}

#[test]
fn a_write_refused_after_the_entries_keeps_them_and_the_step_before() {
    let mut registry = Registry::new();
    registry
        .register(BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any))
        .unwrap();
    registry.register(BlockSchema::new("table", ContentKind::Table, ChildPolicy::None)).unwrap();
    let mut store = Store::new(Arc::new(registry), 1);
    let (table, para) = (BlockId(1), BlockId(2));
    let draft = TableDraft::new(vec![RowId(1)], vec![Column::new(ColumnId(1))]);
    let ops = vec![
        Op::InsertBlock {
            parent: None,
            index: 0,
            block: BlockDraft::new(table, "table").table(draft),
        },
        Op::InsertBlock {
            parent: None,
            index: 1,
            block: BlockDraft::new(para, kinds::PARAGRAPH).text(InlineText::plain("abc")),
        },
    ];
    store.apply(&tx(ops), None).unwrap();
    let cell = CellKey::new(RowId(1), ColumnId(1));
    store.apply(&tx(vec![Op::InsertRow { table, index: 1, row: RowId(2) }]), None).unwrap();
    // The replica refuses the paragraph's edit: its text object is one
    // that holds nothing.
    let held = store.handles.get(&para).unwrap().text.clone();
    store.handles.get_mut(&para).unwrap().text = LoroText::new();
    let before = store.doc.oplog_vv();
    let ops = vec![
        Op::ReplaceText { id: para, range: 0..3, with: InlineText::plain("x") },
        Op::ReplaceCellText { table, cell, range: 0..0, with: InlineText::plain("first") },
    ];
    assert!(store.apply(&tx(ops), None).is_err());
    store.handles.get_mut(&para).unwrap().text = held;
    // Only the cell's entry was written.
    let after = store.doc.oplog_vv();
    assert_ne!(after, before);
    let cells = crate::tables::cells_of(&store.handles[&table].meta).unwrap();
    assert!(matches!(
        crate::tables::slot(&cells, &crate::tables::cell_key(cell)),
        crate::tables::Slot::Text(_)
    ));
    let snapshot = store.snapshot();
    let read = snapshot.get(table).and_then(|block| block.content.table()).unwrap();
    assert_eq!(read.cell(cell), None);
    assert_eq!(snapshot.get(para).unwrap().content.text(), "abc");
    // Undo takes back the row, the step before.
    store.undo().unwrap();
    let snapshot = store.snapshot();
    assert_eq!(snapshot.get(table).and_then(|b| b.content.table()).unwrap().rows(), &[RowId(1)]);
}
