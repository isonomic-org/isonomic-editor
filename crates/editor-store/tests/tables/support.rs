// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(dead_code)]

use std::sync::Arc;

use editor_model::*;
use editor_store::Store;

pub const TABLE: BlockId = BlockId(10);

pub fn registry() -> Arc<Registry> {
    let mut registry = Registry::new();
    registry
        .register(BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any))
        .unwrap();
    registry.register(BlockSchema::new("table", ContentKind::Table, ChildPolicy::None)).unwrap();
    Arc::new(registry)
}

pub fn row(n: u128) -> RowId {
    RowId(1000 + n)
}

pub fn col(n: u128) -> ColumnId {
    ColumnId(2000 + n)
}

pub fn key(r: u128, c: u128) -> CellKey {
    CellKey::new(row(r), col(c))
}

pub fn tx(ops: Vec<Op>) -> Transaction {
    Transaction { ops, selection: None, intent: Intent::Command }
}

/// A store holding a paragraph and, before it, a table of `rows` by
/// `columns` whose cells hold their places.
pub fn store_with(replica: u64, rows: u128, columns: u128) -> Store {
    let mut store = Store::new(registry(), replica);
    let mut draft = TableDraft::new(
        (0..rows).map(row).collect(),
        (0..columns).map(|c| Column::new(col(c))).collect(),
    );
    for r in 0..rows {
        for c in 0..columns {
            draft = draft.cell(key(r, c), InlineText::plain(&format!("{r}.{c}")));
        }
    }
    let table = BlockDraft::new(TABLE, "table").table(draft);
    let after = BlockDraft::new(BlockId(11), kinds::PARAGRAPH).text(InlineText::plain("after"));
    let ops = vec![
        Op::InsertBlock { parent: None, index: 0, block: table },
        Op::InsertBlock { parent: None, index: 1, block: after },
    ];
    store.apply(&tx(ops), None).unwrap();
    store
}

/// A second replica that has everything `store` has, every cell read.
pub fn replica_of(store: &Store, replica: u64) -> Store {
    let mut out = Store::open(registry(), replica, &store.export_snapshot().unwrap()).unwrap();
    out.read_all();
    assert!(!out.pending());
    out
}

pub fn sync(a: &mut Store, b: &mut Store) {
    let (to_b, to_a) =
        (a.export_since(&b.version()).unwrap(), b.export_since(&a.version()).unwrap());
    b.import(&to_b).unwrap();
    a.import(&to_a).unwrap();
}

pub fn table(store: &Store) -> Table {
    store.snapshot().get(TABLE).and_then(|block| block.content.table().cloned()).expect("a table")
}

pub fn text(store: &Store, key: CellKey) -> String {
    table(store).cell(key).map_or_else(String::new, |text| text.text().to_owned())
}

pub fn write(cell: CellKey, range: std::ops::Range<usize>, with: &str) -> Op {
    Op::ReplaceCellText { table: TABLE, cell, range, with: InlineText::plain(with) }
}

pub fn edit(store: &mut Store, op: Op) -> Changes {
    store.apply(&tx(vec![op]), None).unwrap()
}

/// The snapshot is what a fresh replica reads from the saved bytes.
#[track_caller]
pub fn assert_reopens(store: &Store) {
    assert_reads_as(store, &replica_of(store, 99), "");
}

/// Opens what `store` holds under `limits`; the cells are not read yet.
pub fn open_under(store: &Store, replica: u64, limits: &Limits) -> Store {
    let bytes = store.export_snapshot().unwrap();
    Store::open_with_limits(registry(), replica, &bytes, limits.clone()).unwrap()
}

/// Opens what `store` holds under `limits`, and reads every cell.
pub fn open_read(store: &Store, replica: u64, limits: &Limits) -> Store {
    let mut out = open_under(store, replica, limits);
    out.read_all();
    assert!(!out.pending());
    out
}

/// The snapshot and its flags are what a fresh replica under the same
/// limits reads.
#[track_caller]
pub fn assert_fresh_under(store: &Store, limits: &Limits) {
    assert_reads_as(store, &open_read(store, 98, limits), "");
}

/// `ours` shows what `fresh`, every cell read, shows: blocks, flags
/// and tables alike, except that a row of `ours` not read yet shows no
/// cell, and the flag of a table with such rows is not compared. Every
/// cell read is held back or not as in `fresh`.
#[track_caller]
pub fn assert_reads_as(ours: &Store, fresh: &Store, place: &str) {
    assert!(!fresh.pending(), "{place}");
    let (doc, theirs) = (ours.snapshot(), fresh.snapshot());
    assert_eq!(doc.flat(), theirs.flat(), "{place}");
    for id in doc.flat() {
        let (Some(a), Some(b)) = (doc.get(id), theirs.get(id)) else { panic!("{place}") };
        let (Some(one), Some(two)) = (a.content.table(), b.content.table()) else {
            assert_eq!(a, b, "{place}, block {id}");
            assert_eq!(doc.over_limit(id), theirs.over_limit(id), "{place}, block {id}");
            continue;
        };
        if !ours.table_pending(id) {
            assert_eq!(a, b, "{place}, block {id}");
            assert_eq!(doc.over_limit(id), theirs.over_limit(id), "{place}, block {id}");
            continue;
        }
        assert_eq!((one.rows(), one.columns()), (two.rows(), two.columns()), "{place}");
        for row in one.rows() {
            for column in one.columns() {
                let key = CellKey::new(*row, column.id);
                let shown = (one.cell(key), one.held_back(key));
                if ours.row_pending(id, *row) {
                    assert_eq!(shown, (None, false), "{place}, block {id}, {key:?}");
                } else {
                    let read = (two.cell(key), two.held_back(key));
                    assert_eq!(shown, read, "{place}, block {id}, {key:?}");
                }
            }
        }
    }
}
