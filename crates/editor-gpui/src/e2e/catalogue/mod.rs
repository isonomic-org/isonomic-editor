// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every scenario, by the section of `docs/FEATURES.md` it covers, and
//! the features not built yet.

mod blocks;
mod chrome;
mod commands;
mod edges;
mod input;
mod marks;
mod model;
mod sync;

use super::script::Scenario;

/// A feature of `docs/FEATURES.md` that no scenario plays, and why.
pub struct Entry {
    pub feature: u32,
    pub reason: &'static str,
}

/// Every scenario, in feature order.
pub fn catalogue() -> Vec<Scenario> {
    let mut all = Vec::new();
    all.extend(model::scenarios());
    all.extend(commands::scenarios());
    all.extend(blocks::scenarios());
    all.extend(marks::scenarios());
    all.extend(input::scenarios());
    all.extend(chrome::scenarios());
    all.extend(sync::scenarios());
    all.extend(edges::scenarios());
    all
}

/// The scenario of this name.
pub fn entry(name: &str) -> Option<Scenario> {
    catalogue().into_iter().find(|scenario| scenario.name == name)
}

/// The features that are not built, or have nothing a person can do
/// through the editor's window.
pub const UNCOVERED: &[Entry] = &[
    Entry { feature: 8, reason: "not built: prop migration" },
    Entry { feature: 9, reason: "stored only: no tune is shown or set from the window" },
    Entry { feature: 14, reason: "not built: per-actor undo" },
    Entry { feature: 17, reason: "not built: version checkpoints" },
    Entry { feature: 18, reason: "not built: history compaction" },
    Entry { feature: 19, reason: "not built: chunked updates" },
    Entry { feature: 20, reason: "not built: tables" },
    Entry { feature: 38, reason: "not built: cell selection" },
    Entry { feature: 39, reason: "not built: islands" },
    Entry { feature: 50, reason: "not built: table block" },
    Entry { feature: 51, reason: "not built: image, file, bookmark" },
    Entry { feature: 52, reason: "not built: columns" },
    Entry { feature: 53, reason: "not built: equations" },
    Entry { feature: 54, reason: "not built: mention, date, page link" },
    Entry { feature: 56, reason: "not built: view, grid and canvas blocks" },
    Entry { feature: 57, reason: "not built: synced block, button, template" },
    Entry { feature: 71, reason: "not built: files dropped from outside" },
    Entry { feature: 76, reason: "not built: pasting images" },
    Entry { feature: 77, reason: "not built: HTML on the clipboard" },
    Entry { feature: 89, reason: "not built: mention and page-link pickers" },
    Entry { feature: 90, reason: "not built: table grips" },
    Entry { feature: 94, reason: "a host call, no input: tests/preview.rs covers it" },
    Entry { feature: 95, reason: "a time budget: examples/frames.rs measures it" },
    Entry { feature: 98, reason: "export only, nothing to do in the window" },
    Entry { feature: 100, reason: "not built: the host trait" },
    Entry { feature: 101, reason: "not built: extensions and later milestones" },
];
