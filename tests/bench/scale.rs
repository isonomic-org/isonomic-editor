// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Timings for typing, paste, undo and remote sync at scale. Run with
//! `cargo run --release -p editor-qa --example scale -- 10000 50000 100000`.
//! Each size runs on its own store, with the block limit raised to fit.

use std::time::{Duration, Instant};

use editor_commands as cmd;
use editor_model::{InlineText, Intent, Limits, Mark, MarkKind, Op, Selection, Transaction};
use editor_qa::{Session, flat_paragraphs};

fn per(total: Duration, count: usize) -> String {
    format!("{:>9.3} ms", total.as_secs_f64() * 1000.0 / count as f64)
}

fn time<T>(act: impl FnOnce() -> T) -> (T, Duration) {
    let started = Instant::now();
    let out = act();
    (out, started.elapsed())
}

fn typing(session: &mut Session, keys: usize) -> Duration {
    let started = Instant::now();
    for _ in 0..keys {
        let doc = session.doc();
        let tx = cmd::insert_text(&doc, &session.selection, "x", None);
        session.run(tx);
    }
    started.elapsed()
}

fn at_size(blocks: usize) {
    let limits = Limits { blocks: 2 * blocks + 10_000, ..Limits::default() };
    let mut a = Session::with_limits(1, limits.clone());
    let tx = flat_paragraphs(&mut a.store, blocks);
    let (_, build) = time(|| a.store.apply_unrecorded(&tx).expect("build"));
    println!("{blocks} blocks");
    println!("  build in one transaction  {:>9.1} ms", build.as_secs_f64() * 1000.0);
    let (bytes, save) = time(|| a.store.export_snapshot().expect("save"));
    println!(
        "  save                      {:>9.1} ms ({} KiB)",
        save.as_secs_f64() * 1000.0,
        bytes.len() / 1024
    );
    let (mut b, open) = time(|| a.join_with_limits(2, limits.clone()));
    println!("  open                      {:>9.1} ms", open.as_secs_f64() * 1000.0);

    let middle = a.doc().root()[blocks / 2];
    a.selection = Selection::caret(middle, 0);
    let keys = 300;
    println!("  type a key in the middle  {}", per(typing(&mut a, keys), keys));
    let (_, enter) = time(|| {
        let doc = a.doc();
        let tx = cmd::split_block(&doc, &a.selection, a.store.ids());
        a.run(tx);
    });
    println!("  enter in the middle       {}", per(enter, 1));

    let (_, undo) = time(|| a.undo());
    println!("  undo enter                {}", per(undo, 1));
    let (_, undo) = time(|| a.undo());
    println!("  undo {keys} keys (one step)  {}", per(undo, 1));
    let (_, redo) = time(|| a.redo());
    println!("  redo {keys} keys             {}", per(redo, 1));

    let doc = a.doc();
    let some = doc.root()[..1000.min(blocks)].to_vec();
    let fragment = cmd::copy_fragment(&doc, &Selection::Blocks(some)).expect("copy");
    let (_, paste) = time(|| {
        let tx = cmd::insert_fragment(&doc, &a.selection, &fragment, a.store.ids());
        a.run(tx)
    });
    println!("  paste 1,000 blocks        {}", per(paste, 1));
    let (_, undo) = time(|| a.undo());
    println!("  undo the paste            {}", per(undo, 1));

    // Every block pasted again at the start: as many as are there.
    let doc = a.doc();
    let first = doc.root()[0];
    let fragment = cmd::copy_fragment(&doc, &Selection::Blocks(doc.root().to_vec())).expect("copy");
    let caret = Selection::caret(first, 0);
    let (tx, command) = time(|| cmd::insert_fragment(&doc, &caret, &fragment, a.store.ids()));
    println!("  paste all at start, cmd   {}", per(command, 1));
    let (pasted, apply) = time(|| a.run(tx));
    assert!(pasted, "the paste went in");
    println!("  paste all at start, apply {}", per(apply, 1));
    let (_, undo) = time(|| a.undo());
    println!("  undo that paste           {}", per(undo, 1));

    // Remote sync: one key on `a`, sent to `b`, per round.
    let rounds = 100;
    let mut sync_time = Duration::ZERO;
    for _ in 0..rounds {
        let doc = a.doc();
        let tx = cmd::insert_text(&doc, &a.selection, "r", None);
        a.run(tx);
        let started = Instant::now();
        let update = a.store.export_since(&b.store.version()).expect("export");
        b.store.import(&update).expect("import");
        sync_time += started.elapsed();
    }
    println!("  remote key, export+import {}", per(sync_time, rounds));
    println!("  full reads on the receiver: {}", b.store.full_reads());

    let doc = a.doc();
    let all = Selection::Blocks(doc.root().to_vec());
    let props = editor_model::Props::new();
    let (tx, command) = time(|| cmd::convert_block(&doc, &all, editor_model::kinds::QUOTE, &props));
    println!("  convert every block, cmd  {}", per(command, 1));
    let (_, apply) = time(|| a.run(tx));
    println!("  convert every block, apply{}", per(apply, 1));
    a.undo();
    let doc = a.doc();
    let (tx, command) = time(|| cmd::delete_selection(&doc, &all));
    println!("  delete every block, cmd   {}", per(command, 1));
    let (_, delete) = time(|| a.run(tx));
    println!("  delete every block, apply {}", per(delete, 1));
    let (_, undo) = time(|| a.undo());
    println!("  undo the delete           {}", per(undo, 1));
}

fn huge_text() {
    println!("one block of 1 MiB");
    let mut session = Session::new(1);
    let id = session.doc().root()[0];
    let text = "word ".repeat((1 << 20) / 5 - 10);
    let tx = Transaction::new(Intent::Command).op(Op::ReplaceText {
        id,
        range: 0..0,
        with: InlineText::plain(&text),
    });
    session.store.apply(&tx, None).expect("text");
    session.selection = Selection::caret(id, text.len() / 2);
    let keys = 100;
    println!("  type a key, plain runs    {}", per(typing(&mut session, keys), keys));
    let mut marks = Transaction::new(Intent::Command);
    for start in (0..text.len() / 2).step_by(200).take(4_000) {
        marks.ops.push(Op::AddMark {
            id,
            range: start..start + 4,
            mark: Mark::new(MarkKind::Bold, None),
        });
    }
    let (_, marking) = time(|| session.store.apply(&marks, None).expect("marks"));
    println!("  add 4,000 marks at once   {}", per(marking, 1));
    println!("  type a key, 8,000 runs    {}", per(typing(&mut session, keys), keys));

    println!("one block of 24 KiB");
    let mut small = Session::new(2);
    let id = small.doc().root()[0];
    let text = "ab cd ".repeat(4_000);
    let tx = Transaction::new(Intent::Command).op(Op::ReplaceText {
        id,
        range: 0..0,
        with: InlineText::plain(&text),
    });
    small.store.apply(&tx, None).expect("text");
    let doc = small.doc();
    let found = cmd::find_text(&doc, "cd");
    let tx = cmd::replace_matches(&doc, &found, "XY");
    let (_, replace) = time(|| small.run(tx));
    println!("  replace all {} matches  {}", found.len(), per(replace, 1));
}

fn main() {
    let sizes: Vec<usize> = std::env::args().skip(1).filter_map(|n| n.parse().ok()).collect();
    let sizes = if sizes.is_empty() { vec![10_000] } else { sizes };
    for size in sizes {
        at_size(size);
    }
    huge_text();
}
