// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Opens the two windows side by side: `cargo run -p live`.

use isonomic_editor::ui::{
    self, AppContext as _, Bounds, WindowBounds, WindowOptions, assets::Assets, point, px, size,
};
use live::{Pane, Room};

/// Each window's size when it opens, in logical pixels: this app's
/// choice of a window, not a size a view draws with.
const START_WIDTH: f32 = 640.;
const START_HEIGHT: f32 = 640.;

fn main() {
    ui::application().with_assets(Assets).run(|cx| {
        isonomic_editor::init(cx);
        cx.activate(true);
        let room = match Room::new(cx) {
            Ok(room) => room,
            Err(error) => {
                eprintln!("{error}");
                return cx.quit();
            }
        };
        let both = Bounds::centered(None, size(px(2. * START_WIDTH), px(START_HEIGHT)), cx);
        for (second, title) in [(false, "Ada"), (true, "Ben")] {
            let left = both.origin.x + px(if second { START_WIDTH } else { 0. });
            let place =
                Bounds::new(point(left, both.origin.y), size(px(START_WIDTH), px(START_HEIGHT)));
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(place)),
                ..Default::default()
            };
            let opened = ui::open_window(options, cx, |window, cx| {
                let pane = cx.new(|cx| Pane::new(&room, second, cx));
                let editor = pane.read(cx).editor().clone();
                editor.focus(window, cx);
                pane
            });
            if let Ok((window, _)) = opened {
                let _ = window.update(cx, |_, window, _| window.set_window_title(title));
            }
        }
    });
}
