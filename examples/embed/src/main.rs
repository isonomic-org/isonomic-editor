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

fn main() {
    let path = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("embed-demo.doc"));
    ui::application().with_assets(Assets).run(move |cx| {
        isonomic_editor::init(cx);
        cx.activate(true);
        let bounds = Bounds::centered(None, size(px(1200.), px(760.)), cx);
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
