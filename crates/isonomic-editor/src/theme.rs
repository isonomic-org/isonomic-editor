// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Theme hooks.
//!
//! The editor draws with the app's component-library theme and no
//! colors or sizes of its own, so theming the app themes the editor.
//! These are the calls an app makes for that; every editor redraws
//! after each.

use ui::App;

pub use ui::component::{Theme, ThemeMode as Appearance};

/// Switches every window to the light or the dark theme.
pub fn set_appearance(appearance: Appearance, cx: &mut App) {
    Theme::change(appearance, None, cx);
}

/// The appearance in use.
pub fn appearance(cx: &App) -> Appearance {
    Theme::global(cx).mode
}

/// Changes the theme in place, such as its colors, radius or font,
/// and redraws every window.
pub fn update<R>(cx: &mut App, edit: impl FnOnce(&mut Theme) -> R) -> R {
    Theme::update(cx, edit)
}

/// The theme in use, to read its tokens.
pub fn current(cx: &App) -> &Theme {
    Theme::global(cx)
}
