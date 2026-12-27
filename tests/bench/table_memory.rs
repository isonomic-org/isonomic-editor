// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What small tables cost. Run with
//! `cargo run --release -p editor-qa --example table_memory -- 10000`
//! On Linux it prints the peak memory of the process too.

use editor_model::{Limits, SeqIds};

fn main() {
    let count: usize = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(10_000);
    let text = "| a | b |\n|---|---|\n| c | d |\n\n".repeat(count);
    let limits = Limits { blocks: count * 2 + 10, paste_bytes: usize::MAX, ..Limits::default() };
    let doc = editor_formats::from_markdown_with_limits(
        &text,
        editor_qa::registry(),
        &mut SeqIds::new(1),
        limits,
    )
    .expect("read")
    .doc;
    println!("{} blocks from {} KiB of Markdown", doc.len(), text.len() / 1024);
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    if let Some(peak) = status.lines().find(|line| line.starts_with("VmHWM")) {
        println!("{peak}");
    }
}
