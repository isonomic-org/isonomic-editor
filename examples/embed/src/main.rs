// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Opens the demo in a window.
//!
//! `cargo run -p embed [path]`: the document is saved to and loaded
//! from `path`, by default a file in the temporary directory. When the
//! file exists, the demo opens it.

use std::path::PathBuf;

use embed::Demo;
use isonomic_editor::ui::{
    self, AppContext as _, Bounds, WindowBounds, WindowOptions, assets::Assets, px, size,
};

/// The window's size when it opens, in logical pixels. This is the
/// host's choice of a window, which the person then resizes, not a
/// size the view draws with, so it is no theme token; what the editor
/// draws takes its sizes from the theme.
const START_WIDTH: f32 = 1200.;
const START_HEIGHT: f32 = 760.;

fn main() {
    let path = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("embed-demo.doc"));
    ui::application().with_assets(Assets).run(move |cx| {
        isonomic_editor::init(cx);
        cx.activate(true);
        let bounds = Bounds::centered(None, size(px(START_WIDTH), px(START_HEIGHT)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        let opened = ui::open_window(options, cx, |window, cx| {
            let demo = cx.new(|cx| Demo::new(path, cx));
            let left = demo.read(cx).left().clone();
            left.focus(window, cx);
            demo
        });
        if let Ok((window, _)) = opened {
            let _ = window.update(cx, |_, window, _| {
                window.activate_window();
                window.set_window_title("Editor embedding demo");
            });
        }
    });
}
