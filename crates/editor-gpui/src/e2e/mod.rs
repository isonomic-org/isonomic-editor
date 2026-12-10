// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The end-to-end harness, behind the `e2e` feature.
//!
//! A scenario is a document and a list of [`Step`]s: the things a
//! person does (typing, composing with an input method, clicking,
//! dragging, keys, the clipboard) and the [`Check`]s that follow them.
//! Every input goes in as a window event, through the same dispatch a
//! platform window uses, so key bindings, the input handler, hit
//! testing and the frame's geometry are all exercised.
//!
//! [`TestWindow`] plays a scenario in a headless window with the real
//! text system, and with the real renderer when one starts, so it can
//! save screenshots. `examples/e2e_window.rs` plays the same scenario
//! in an ordinary window, a step at a time, for watching or recording.
//! [`catalogue`] lists the scenarios, one or more for each feature of
//! `docs/FEATURES.md`.

mod catalogue;
mod check;
mod play;
mod script;
mod window;

pub use catalogue::{Entry, UNCOVERED, catalogue, entry};
pub use play::{Failure, Outcome, Player};
pub use script::{Check, Probe, Scenario, Step, TablePart, Target};
pub use window::{Host, SHOTS_ENV, TestWindow};
