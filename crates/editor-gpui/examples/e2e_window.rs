// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Plays an end-to-end scenario in an ordinary window, an input at a
//! time, so it can be watched or recorded. Prints `pass` or the step
//! that failed, and exits with 0 or 1.
//!
//! `cargo run -p editor-gpui --features e2e --example e2e_window -- <scenario> [ms per input]`
//! `cargo run -p editor-gpui --features e2e --example e2e_window -- --list`
//!
//! `EDITOR_E2E_START_MS` (default 1500) is the wait for the first frames
//! before the first input, and `EDITOR_E2E_HOLD_MS` (default 2500) how
//! long the last frame stays up before the window closes. With
//! `EDITOR_E2E_KEEP_GOING=1` a failed check is printed and the rest of
//! the scenario still plays, so a recording shows what follows.

extern crate ui as gpui;

use std::cell::Cell;
use std::process::exit;
use std::rc::Rc;
use std::time::Duration;

use editor_gpui::e2e::{Host, Outcome, Player, catalogue, entry};
use ui::assets::Assets;
use ui::{AppContext as _, Bounds, Focusable as _, WindowBounds, WindowOptions};

fn millis(name: &str, default: u64) -> Duration {
    let ms = std::env::var(name).ok().and_then(|ms| ms.parse().ok()).unwrap_or(default);
    Duration::from_millis(ms)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let name = args.next().unwrap_or_else(|| "--list".to_owned());
    if name == "--list" {
        for scenario in catalogue() {
            println!("{}", scenario.name);
        }
        return;
    }
    let pace: u64 = args.next().and_then(|ms| ms.parse().ok()).unwrap_or(120);
    let (start, hold) = (millis("EDITOR_E2E_START_MS", 1500), millis("EDITOR_E2E_HOLD_MS", 2500));
    let keep_going = std::env::var_os("EDITOR_E2E_KEEP_GOING").is_some();
    let Some(scenario) = entry(&name) else {
        eprintln!("no scenario {name}; --list names them");
        exit(2);
    };
    ui::application().with_assets(Assets).run(move |cx| {
        ui::init(cx);
        editor_gpui::init(cx);
        cx.activate(true);
        let bounds = Bounds::centered(None, Host::size(scenario.editors), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        let mut editors = Vec::new();
        let opened = ui::open_window(options, cx, |window, cx| {
            editors = Host::editors(&scenario, cx);
            let focus = editors[0].read(cx).focus_handle(cx);
            window.focus(&focus, cx);
            cx.new(|_| Host { editors: editors.clone() })
        });
        let Ok((handle, _)) = opened else {
            eprintln!("could not open a window");
            exit(2);
        };
        let _ = handle.update(cx, |_, window, _| window.set_window_title(&name));
        let mut player = Player::new(scenario);
        cx.spawn(async move |cx| {
            // Let the first frames draw before the first input.
            cx.background_executor().timer(start).await;
            let mut failed = false;
            let code = loop {
                let outcome = handle.update(cx, |_, window, cx| player.next(&editors, window, cx));
                let wait = match outcome {
                    Ok(Ok(Outcome::Next)) | Ok(Ok(Outcome::Shot(_))) => pace,
                    Ok(Ok(Outcome::Pause(ms))) => ms,
                    Ok(Ok(Outcome::Done)) if failed => break 1,
                    Ok(Ok(Outcome::Done)) => {
                        println!("pass {}", player.name);
                        break 0;
                    }
                    Ok(Err(failure)) => {
                        println!("FAIL {failure}");
                        if !keep_going {
                            break 1;
                        }
                        failed = true;
                        pace
                    }
                    Err(error) => {
                        println!("FAIL {}: the window closed: {error}", player.name);
                        break 1;
                    }
                };
                // Checks read the last frame, so let the platform draw
                // the input before the next one: two frame callbacks
                // mean one whole frame came between.
                for _ in 0..2 {
                    let drawn = Rc::new(Cell::new(false));
                    let set = drawn.clone();
                    let _ = handle.update(cx, |_, window, _| {
                        window.on_next_frame(move |_, _| set.set(true));
                        window.refresh();
                    });
                    for _ in 0..400 {
                        if drawn.get() {
                            break;
                        }
                        cx.background_executor().timer(Duration::from_millis(5)).await;
                    }
                }
                cx.background_executor().timer(Duration::from_millis(wait)).await;
            };
            // Hold the last frame, so a recording shows where it ended.
            cx.background_executor().timer(hold).await;
            exit(code);
        })
        .detach();
    });
}
