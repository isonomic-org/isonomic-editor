// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Replicas that edit the same tables at once, undo and redo, and
//! exchange their updates in random order, end identical with no
//! repair: the snapshot of each is what a fresh read of its bytes gives.

use std::sync::Arc;

use editor_model::{
    BlockDraft, BlockId, BlockSchema, CellKey, ChildPolicy, Column, ColumnSetting, ContentKind,
    IdSource as _, InlineText, Intent, Mark, MarkKind, Op, Registry, Table, TableDraft,
    Transaction,
};
use editor_qa::{PIECES, Rng, fingerprint, table_problems};
use editor_store::Store;

const TABLE: BlockId = BlockId(7);

fn registry() -> Arc<Registry> {
    let mut registry = editor_blocks::standard_registry();
    registry.register(BlockSchema::new("table", ContentKind::Table, ChildPolicy::None)).unwrap();
    Arc::new(registry)
}

fn first() -> Store {
    let mut store = Store::new(registry(), 1);
    let rows: Vec<_> = (0..3).map(|_| store.ids().next_row()).collect();
    let columns: Vec<_> = (0..3).map(|_| Column::new(store.ids().next_column())).collect();
    let mut draft = TableDraft::new(rows.clone(), columns.clone());
    for row in &rows {
        draft = draft.cell(CellKey::new(*row, columns[0].id), InlineText::plain("x"));
    }
    let table = BlockDraft::new(TABLE, "table").table(draft);
    let after = BlockDraft::new(BlockId(8), "paragraph");
    let ops = vec![
        Op::InsertBlock { parent: None, index: 0, block: table },
        Op::InsertBlock { parent: None, index: 1, block: after },
    ];
    store.apply_unrecorded(&Transaction { ops, selection: None, intent: Intent::Command }).unwrap();
    store
}

fn table(store: &Store) -> Option<Table> {
    store.snapshot().get(TABLE).and_then(|block| block.content.table().cloned())
}

/// One edit, undo or redo on a replica; refused ones change nothing.
fn act(store: &mut Store, rng: &mut Rng) {
    match rng.below(12) {
        0 => {
            store.undo();
            return;
        }
        1 => {
            store.redo();
            return;
        }
        _ => {}
    }
    let Some(t) = table(store) else {
        store.undo();
        return;
    };
    let rows = t.rows().to_vec();
    let columns: Vec<_> = t.columns().iter().map(|column| column.id).collect();
    let cell = |rng: &mut Rng| {
        (!rows.is_empty() && !columns.is_empty())
            .then(|| CellKey::new(*rng.pick(&rows), *rng.pick(&columns)))
    };
    let op = match rng.below(13) {
        0 | 1 => Op::InsertRow {
            table: TABLE,
            index: rng.below(rows.len() + 1),
            row: store.ids().next_row(),
        },
        2 if !rows.is_empty() => Op::RemoveRow { table: TABLE, row: *rng.pick(&rows) },
        3 if !rows.is_empty() => {
            Op::MoveRow { table: TABLE, row: *rng.pick(&rows), index: rng.below(rows.len()) }
        }
        4 => {
            let column = Column::new(store.ids().next_column());
            Op::InsertColumn { table: TABLE, index: rng.below(columns.len() + 1), column }
        }
        5 if !columns.is_empty() => Op::RemoveColumn { table: TABLE, column: *rng.pick(&columns) },
        6 if !columns.is_empty() => Op::MoveColumn {
            table: TABLE,
            column: *rng.pick(&columns),
            index: rng.below(columns.len()),
        },
        7 if !columns.is_empty() => {
            let set = ColumnSetting::Width(rng.chance(70).then(|| 2.0 + rng.below(50) as f64));
            Op::SetColumn { table: TABLE, column: *rng.pick(&columns), set }
        }
        8..=10 => {
            let Some(key) = cell(rng) else { return };
            let len = t.cell(key).map_or(0, InlineText::len);
            let text = t.cell(key).map_or("", InlineText::text).to_owned();
            let at = if rng.chance(50) { len } else { 0 };
            let cut = if rng.chance(20) && editor_model::is_grapheme_boundary(&text, 0) {
                0..len
            } else {
                at..at
            };
            let count = 1 + rng.below(2);
            let with = InlineText::plain(&rng.text(PIECES, count));
            Op::ReplaceCellText { table: TABLE, cell: key, range: cut, with }
        }
        11 => {
            let Some(key) = cell(rng) else { return };
            let len = t.cell(key).map_or(0, InlineText::len);
            Op::AddCellMark {
                table: TABLE,
                cell: key,
                range: 0..len,
                mark: Mark::new(MarkKind::Bold, None),
            }
        }
        _ => {
            if rng.chance(85) {
                return;
            }
            Op::RemoveBlock { id: TABLE }
        }
    };
    let intent = if rng.chance(50) { Intent::Typing } else { Intent::Command };
    let _ = store.apply(&Transaction { ops: vec![op], selection: None, intent }, None);
}

/// Hands each replica the others' updates, in random order.
fn exchange(stores: &mut [Store], rng: &mut Rng) {
    let mut parcels: Vec<(usize, Vec<u8>)> = Vec::new();
    for to in 0..stores.len() {
        for from in 0..stores.len() {
            if from != to {
                parcels.push((to, stores[from].export_since(&stores[to].version()).unwrap()));
            }
        }
    }
    while !parcels.is_empty() {
        let (to, bytes) = parcels.swap_remove(rng.below(parcels.len()));
        stores[to].import(&bytes).unwrap();
    }
}

fn converge(seed: u64, replicas: usize, rounds: usize) {
    let mut rng = Rng::new(seed);
    let start = first().export_snapshot().unwrap();
    let mut stores: Vec<Store> =
        (0..replicas).map(|n| Store::open(registry(), n as u64 + 1, &start).unwrap()).collect();
    for round in 0..rounds {
        let who = rng.below(replicas);
        act(&mut stores[who], &mut rng);
        let found = table_problems(&stores[who].snapshot());
        assert!(found.is_empty(), "seed {seed} round {round}: {found:#?}");
        // Replicas open with no cell read and read a slice at a time;
        // one that has read every cell shows what a fresh load does.
        stores[who].read_more(6);
        if !stores[who].pending() {
            let mut fresh =
                Store::open(registry(), 90, &stores[who].export_snapshot().unwrap()).unwrap();
            fresh.read_all();
            let ours = fingerprint(&stores[who].snapshot());
            let theirs = fingerprint(&fresh.snapshot());
            assert_eq!(ours, theirs, "seed {seed} round {round}: replica {who} reopened");
        }
        if rng.chance(15) {
            exchange(&mut stores, &mut rng);
        }
    }
    for _ in 0..3 {
        exchange(&mut stores, &mut rng);
    }
    for store in &mut stores {
        store.read_all();
    }
    let expected = fingerprint(&stores[0].snapshot());
    for (n, store) in stores.iter().enumerate() {
        assert!(store.repair_error().is_none(), "seed {seed}: replica {n} needed a repair");
        assert_eq!(fingerprint(&store.snapshot()), expected, "seed {seed}: replica {n} differs");
        let mut fresh = Store::open(registry(), 90, &store.export_snapshot().unwrap()).unwrap();
        fresh.read_all();
        assert_eq!(fingerprint(&fresh.snapshot()), expected, "seed {seed}: replica {n} reopened");
        assert!(table_problems(&store.snapshot()).is_empty());
    }
}

#[test]
fn two_replicas_editing_tables_converge() {
    for seed in 1..=12 {
        converge(seed, 2, 150);
    }
}

#[test]
fn three_replicas_editing_tables_converge() {
    for seed in 40..=47 {
        converge(seed, 3, 180);
    }
}

/// The same row removed on every replica, the removals undone on every
/// replica, and the row removed again.
#[test]
fn removed_everywhere_undone_everywhere_and_removed_again() {
    let start = first().export_snapshot().unwrap();
    let mut stores: Vec<Store> =
        (1..=3).map(|n| Store::open(registry(), n, &start).unwrap()).collect();
    let row = table(&stores[0]).unwrap().rows()[1];
    let mut rng = Rng::new(5);
    let remove = Transaction {
        ops: vec![Op::RemoveRow { table: TABLE, row }],
        selection: None,
        intent: Intent::Command,
    };
    for store in &mut stores {
        store.apply(&remove, None).unwrap();
    }
    exchange(&mut stores, &mut rng);
    for store in &mut stores {
        store.undo().unwrap();
    }
    exchange(&mut stores, &mut rng);
    let back = table(&stores[0]).unwrap();
    assert_eq!(back.rows().iter().filter(|r| **r == row).count(), 1);
    stores[1].apply(&remove, None).unwrap();
    exchange(&mut stores, &mut rng);
    exchange(&mut stores, &mut rng);
    for store in &stores {
        assert!(!table(store).unwrap().has_row(row));
        assert_eq!(fingerprint(&store.snapshot()), fingerprint(&stores[0].snapshot()));
    }
}
