// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cold opens of documents full of table cells, against the budgets
//! the cell limits must meet (B35): one table of 50,000 filled cells
//! in 150 ms, and a document of 200,000 filled cells in 1 s, each to
//! its first screen, the other cells read afterwards (B36).
//!
//! Each time is scaled by how fast this machine opens 10,000
//! paragraphs, whose budget is also 150 ms (B16): a time is multiplied
//! by 150 ms over the paragraph open measured here, so a slow machine
//! does not miss a budget a fast one meets. The opens are made in
//! turn, several times, and the median of each is kept. Run with
//! `cargo run --release -p editor-store --example table_open`; pass
//! `--check` to exit with an error when a scaled time misses its
//! budget, as CI does.

use std::sync::Arc;
use std::time::{Duration, Instant};

use editor_model::*;
use editor_store::Store;

/// Opens of each document measured; the median is kept.
const RUNS: usize = 7;
/// Rows of the first table read for the first screen.
const SCREEN_ROWS: usize = 50;
/// The budget of opening 10,000 blocks (B16), the scale's reference.
const PARAGRAPHS_BUDGET: Duration = Duration::from_millis(150);
const PARAGRAPHS: usize = 10_000;

fn registry() -> Arc<Registry> {
    let mut registry = Registry::new();
    let paragraph = BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any);
    registry.register(paragraph).expect("paragraph");
    registry
        .register(BlockSchema::new("table", ContentKind::Table, ChildPolicy::None))
        .expect("table");
    Arc::new(registry)
}

fn saved(blocks: Vec<BlockDraft>) -> Vec<u8> {
    let mut store = Store::new(registry(), 1);
    let ops = blocks
        .into_iter()
        .enumerate()
        .map(|(index, block)| Op::InsertBlock { parent: None, index, block })
        .collect();
    let tx = Transaction { ops, selection: None, intent: Intent::Command };
    store.apply(&tx, None).expect("insert the blocks");
    store.export_snapshot().expect("export")
}

/// The saved bytes of 10,000 paragraphs of one sentence each.
fn paragraphs() -> Vec<u8> {
    let text = "The quick brown fox jumps over the lazy dog.";
    saved(
        (0..PARAGRAPHS as u128)
            .map(|at| {
                BlockDraft::new(BlockId(at + 1), kinds::PARAGRAPH).text(InlineText::plain(text))
            })
            .collect(),
    )
}

/// The saved bytes of `tables` tables of 10,000 rows by 5 columns,
/// every cell holding a word.
fn tables(tables: u128) -> Vec<u8> {
    let table = |at: u128| {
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
        BlockDraft::new(BlockId(at + 1), "table").table(draft)
    };
    saved((0..tables).map(table).collect())
}

/// A cold open of 10,000 paragraphs.
fn open_paragraphs(bytes: &[u8]) -> Duration {
    let started = Instant::now();
    let store = Store::open(registry(), 2, bytes).expect("open");
    let took = started.elapsed();
    assert_eq!(store.snapshot().len(), PARAGRAPHS, "every paragraph opened");
    took
}

/// A cold open to the first screen: the document opened and the first
/// rows of its first table read (B36). Gives the store, to read the
/// rest when asked.
fn open_screen(bytes: &[u8]) -> (Duration, Store) {
    let started = Instant::now();
    let mut store = Store::open(registry(), 2, bytes).expect("open");
    let first = store.snapshot().flat()[0];
    let rows: Vec<RowId> = store
        .snapshot()
        .get(first)
        .and_then(|block| block.content.table())
        .map(|table| table.rows().iter().take(SCREEN_ROWS).copied().collect())
        .unwrap_or_default();
    store.read_rows(first, &rows);
    (started.elapsed(), store)
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

fn ms(time: Duration) -> String {
    format!("{:.1} ms", time.as_secs_f64() * 1e3)
}

struct Case {
    name: &'static str,
    bytes: Vec<u8>,
    budget: Duration,
    cells: usize,
    times: Vec<Duration>,
}

fn main() {
    let check = std::env::args().any(|arg| arg == "--check");
    let reference = paragraphs();
    let mut cases = [
        ("50,000 cells, 1 table", tables(1), Duration::from_millis(150), 50_000),
        ("200,000 cells, 4 tables", tables(4), Duration::from_secs(1), 200_000),
    ]
    .map(|(name, bytes, budget, cells)| Case { name, bytes, budget, cells, times: Vec::new() });

    // The opens are made in turn, so a machine that slows down part of
    // the way through slows the reference and the tables alike.
    let mut reference_times = Vec::new();
    for _ in 0..RUNS {
        reference_times.push(open_paragraphs(&reference));
        for case in &mut cases {
            case.times.push(open_screen(&case.bytes).0);
        }
    }
    let paragraphs = median(reference_times).max(Duration::from_micros(1));
    let scale = PARAGRAPHS_BUDGET.as_secs_f64() / paragraphs.as_secs_f64();

    println!("Cold opens to the first screen, median of {RUNS}, scaled by {scale:.3}");
    println!("(150 ms over the open of {PARAGRAPHS} paragraphs on this machine)\n");
    println!(
        "{:<26} {:>10} {:>10} {:>10} {:>8}  {:>12} {:>9}",
        "document", "measured", "scaled", "budget", "result", "rest read", "cells"
    );
    println!(
        "{:<26} {:>10} {:>10} {:>10} {:>8}  {:>12} {:>9}",
        "10,000 paragraphs",
        ms(paragraphs),
        ms(PARAGRAPHS_BUDGET),
        ms(PARAGRAPHS_BUDGET),
        "scale",
        "",
        ""
    );
    let mut missed = false;
    for case in &cases {
        let measured = median(case.times.clone());
        let scaled = measured.mul_f64(scale);
        let fits = scaled <= case.budget;
        missed |= !fits;
        // Reading the rest once, as the background read does, shows
        // the open held every cell.
        let (_, mut store) = open_screen(&case.bytes);
        let started = Instant::now();
        store.read_all();
        let rest = started.elapsed();
        let filled = store.snapshot().filled_cells();
        assert_eq!(filled, case.cells, "{}: every cell read", case.name);
        println!(
            "{:<26} {:>10} {:>10} {:>10} {:>8}  {:>12} {:>9}",
            case.name,
            ms(measured),
            ms(scaled),
            ms(case.budget),
            if fits { "ok" } else { "MISSED" },
            ms(rest),
            filled
        );
    }
    if missed {
        println!("\nA scaled time is over its budget (B35).");
        if check {
            std::process::exit(1);
        }
    }
}
