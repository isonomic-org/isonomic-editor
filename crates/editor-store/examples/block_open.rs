// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cold opens of documents of 10,000 and 50,000 paragraphs, the store
//! alone, against the budgets of B16: 150 ms and 1 s. The opens are made
//! in turn, several times, and the median of each is kept. Run with
//! `cargo run --release -p editor-store --example block_open`.
//!
//! The times are this machine's; the budgets are the Intel test Mac's,
//! and the view adds its share. The example prints them side by side
//! and checks nothing.

use std::sync::Arc;
use std::time::{Duration, Instant};

use editor_model::*;
use editor_store::Store;

/// Opens of each document measured; the median is kept.
const RUNS: usize = 5;

fn registry() -> Arc<Registry> {
    let mut registry = Registry::new();
    let paragraph = BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any);
    registry.register(paragraph).expect("paragraph");
    Arc::new(registry)
}

/// The saved bytes of `count` paragraphs of one sentence each, added
/// one after another as typing them would.
fn paragraphs(count: usize) -> Vec<u8> {
    let text = "The quick brown fox jumps over the lazy dog.";
    let mut store = Store::new(registry(), 1);
    let ops = (0..count)
        .map(|index| {
            let block = BlockDraft::new(BlockId(index as u128 + 1), kinds::PARAGRAPH)
                .text(InlineText::plain(text));
            Op::InsertBlock { parent: None, index, block }
        })
        .collect();
    let tx = Transaction { ops, selection: None, intent: Intent::Command };
    store.apply(&tx, None).expect("insert the blocks");
    store.export_snapshot().expect("export")
}

fn open(bytes: &[u8], count: usize) -> Duration {
    let started = Instant::now();
    let store = Store::open(registry(), 2, bytes).expect("open");
    let took = started.elapsed();
    assert_eq!(store.snapshot().len(), count, "every paragraph opened");
    took
}

fn main() {
    let cases = [(10_000, Duration::from_millis(150)), (50_000, Duration::from_secs(1))];
    let saved: Vec<Vec<u8>> = cases.iter().map(|(count, _)| paragraphs(*count)).collect();
    let mut times = vec![Vec::new(); cases.len()];
    for _ in 0..RUNS {
        for (at, (count, _)) in cases.iter().enumerate() {
            times[at].push(open(&saved[at], *count));
        }
    }
    println!("Cold opens of the store alone, median of {RUNS}\n");
    println!("{:<20} {:>10} {:>10} {:>10}", "document", "bytes", "measured", "budget");
    for (at, (count, budget)) in cases.iter().enumerate() {
        times[at].sort();
        let median = times[at][RUNS / 2];
        println!(
            "{:<20} {:>10} {:>10} {:>10}",
            format!("{count} paragraphs"),
            saved[at].len(),
            format!("{:.1} ms", median.as_secs_f64() * 1e3),
            format!("{:.0} ms", budget.as_secs_f64() * 1e3),
        );
    }
}
