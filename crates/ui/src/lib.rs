// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The component library, re-exported. Every other crate in this
//! workspace reaches it through here, so its version is pinned in
//! one place.

pub use isonomic_ui::*;

/// Windows has no default offscreen renderer for recorded tests.
#[cfg(all(windows, feature = "test-support", not(feature = "fast")))]
pub use gpui_wgpu::{CosmicTextSystem, WgpuHeadlessRenderer};
