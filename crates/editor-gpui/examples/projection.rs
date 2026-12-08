// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Times frames over a long document and counts what each one projects:
//! typing in the middle, pressing Enter there, and moving the caret.
//! For comparison it also times listing every row from the document,
//! which every frame did before rows were kept between frames.
//!
//! `cargo run --release -p editor-gpui --example projection [blocks]`

use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use editor_gpui::{EditorState, EditorView};
use editor_model::Selection;
use ui::assets::Assets;
use ui::{AppContext as _, Bounds, HeadlessAppContext, WindowBounds, WindowOptions, px, size};

const FRAMES: usize = 200;

/// Sections of a heading and items, each item holding a nested one.
fn document(blocks: usize) -> String {
    let mut out = String::new();
    let (mut made, mut index) = (0, 0);
    while made < blocks {
        if index % 10 == 0 || made + 1 == blocks {
            out.push_str(&format!("## Section {index}\n\n"));
            made += 1;
        } else {
            out.push_str(&format!("- item {index} with **bold**\n  - nested {index}\n\n"));
            made += 2;
        }
        index += 1;
    }
    out
}

fn ms(time: Duration) -> f64 {
    time.as_secs_f64() * 1e3
}

fn main() -> ExitCode {
    let blocks = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(10_000);
    let mut cx = HeadlessAppContext::with_platform(
        ui::platform::current_platform(true).text_system(),
        Arc::new(Assets),
        ui::platform::current_headless_renderer,
    );
    cx.update(|cx| {
        ui::init(cx);
        editor_gpui::init(cx);
    });
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: Default::default(),
            size: size(px(900.), px(1200.)),
        })),
        focus: false,
        show: false,
        ..Default::default()
    };
    let text = document(blocks);
    let mut made = None;
    let opened = cx.update(|cx| {
        ui::open_window(options, cx, |_, cx| {
            let state = cx.new(|cx| EditorState::from_markdown(&text, 1, cx));
            made = Some(state.clone());
            cx.new(|cx| EditorView::new(state, cx))
        })
    });
    let (Ok((handle, view)), Some(state)) = (opened, made) else {
        eprintln!("could not open an offscreen window");
        return ExitCode::FAILURE;
    };
    if cx.update_window(handle, |_, window, cx| window.draw(cx).clear(cx)).is_err() {
        return ExitCode::FAILURE;
    }
    let doc = cx.update(|cx| state.read(cx).snapshot());
    println!("{} blocks", doc.len());
    let started = Instant::now();
    for _ in 0..FRAMES {
        std::hint::black_box(cx.update(|cx| state.read(cx).visible_order(&doc)));
    }
    println!(
        "listing every row                    {:>7.3} ms",
        ms(started.elapsed()) / FRAMES as f64
    );

    let middle = doc.flat()[doc.len() / 2];
    cx.update(|cx| state.update(cx, |state, cx| state.select(Selection::caret(middle, 0), cx)));
    let passes = ["typing a character", "pressing Enter", "moving the caret down"];
    for (pass, label) in passes.iter().enumerate() {
        let mut times = Vec::with_capacity(FRAMES);
        let before = cx.update(|cx| view.read(cx).projection_counts());
        for _ in 0..FRAMES {
            let drawn = cx.update_window(handle, |_, window, cx| {
                state.update(cx, |state, cx| match pass {
                    0 => state.insert_text("a", cx),
                    1 => state.newline(cx),
                    _ => state.move_by_block(true, false, cx),
                });
                let started = Instant::now();
                window.draw(cx).clear(cx);
                started.elapsed()
            });
            let Ok(elapsed) = drawn else { return ExitCode::FAILURE };
            times.push(elapsed);
        }
        let after = cx.update(|cx| view.read(cx).projection_counts());
        times.sort();
        let mean = times.iter().sum::<Duration>() / FRAMES as u32;
        let per = |count: usize| count as f64 / FRAMES as f64;
        println!(
            "{label:<24} a frame: mean {:>6.2} ms, 99th {:>6.2} ms; {:.1} nodes, {:.1} subtrees \
             and {:.2} listings of the rows",
            ms(mean),
            ms(times[FRAMES * 99 / 100]),
            per(after.nodes - before.nodes),
            per(after.subtrees - before.subtrees),
            per(after.orders - before.orders),
        );
    }
    ExitCode::SUCCESS
}
