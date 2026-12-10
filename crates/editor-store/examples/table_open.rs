// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cold opens of documents full of table cells, against the budgets
//! the cell limits must meet (B35): one table of 50,000 filled cells
//! in 150 ms, and a document of 200,000 filled cells in 1 s, each to
//! its first screen, the other cells read afterwards (B36). Run with
//! `cargo run --release -p editor-store --example table_open`; pass
//! `--check` to fail when a budget is missed.

use std::sync::Arc;
use std::time::{Duration, Instant};

use editor_model::*;
use editor_store::Store;

fn registry() -> Arc<Registry> {
    let mut registry = Registry::new();
    let paragraph = BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any);
    registry.register(paragraph).expect("paragraph");
    registry
        .register(BlockSchema::new("table", ContentKind::Table, ChildPolicy::None))
        .expect("table");
    Arc::new(registry)
}

/// The saved bytes of `tables` tables of 10,000 rows by 5 columns,
/// every cell holding a word.
fn document(tables: u128) -> Vec<u8> {
    let mut store = Store::new(registry(), 1);
    for at in 0..tables {
        let rows: Vec<RowId> = (0..10_000).map(|r| RowId((at << 32) + r + 1)).collect();
        let columns: Vec<Column> =
            (0..5).map(|c| Column::new(ColumnId((at << 32) + (1 << 20) + c))).collect();
        let mut draft = TableDraft::new(rows.clone(), columns.clone());
        for (r, row) in rows.iter().enumerate() {
            for column in &columns {
                draft =
                    draft.cell(CellKey::new(*row, column.id), InlineText::plain(&format!("w{r}")));
            }
        }
        let id = BlockId(at + 1);
        let block = BlockDraft::new(id, "table").table(draft);
        let tx = Transaction {
            ops: vec![Op::InsertBlock { parent: None, index: at as usize, block }],
            selection: None,
            intent: Intent::Command,
        };
        store.apply(&tx, None).expect("insert a table");
    }
    store.export_snapshot().expect("export")
}

/// The fastest of three cold opens to the first screen: the document
/// opened and the first 50 rows of its first table read (B36). Then
/// how long reading every other cell takes, as the background read
/// does, and the filled cells it ends with.
fn open(bytes: &[u8]) -> (Duration, Duration, usize, usize) {
    let mut best = (Duration::MAX, Duration::MAX);
    let mut counts = (0, 0);
    for _ in 0..3 {
        let started = Instant::now();
        let mut store = Store::open(registry(), 2, bytes).expect("open");
        let first = store.snapshot().flat()[0];
        let rows: Vec<RowId> = store
            .snapshot()
            .get(first)
            .and_then(|block| block.content.table())
            .map(|table| table.rows().iter().take(50).copied().collect())
            .unwrap_or_default();
        store.read_rows(first, &rows);
        let screen = started.elapsed();
        let started = Instant::now();
        store.read_all();
        best = (best.0.min(screen), best.1.min(started.elapsed()));
        counts = (store.snapshot().filled_cells(), store.cell_passes());
    }
    (best.0, best.1, counts.0, counts.1)
}

fn main() {
    let check = std::env::args().any(|arg| arg == "--check");
    let mut missed = false;
    for (tables, budget) in [(1, Duration::from_millis(150)), (4, Duration::from_secs(1))] {
        let bytes = document(tables);
        let (took, rest, filled, passes) = open(&bytes);
        let fits = took <= budget;
        missed |= !fits;
        println!(
            "cold open, {tables} table(s), {} KiB, to the first screen: {took:?} \
             (budget {budget:?}{}); the rest read in {rest:?}, {filled} filled cells \
             ({passes} passes over held-back cells)",
            bytes.len() / 1024,
            if fits { "" } else { ", missed" },
        );
    }
    if check && missed {
        std::process::exit(1);
    }
}
