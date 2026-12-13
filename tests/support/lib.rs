// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared pieces for the stress, integration and scale tests: a seeded
//! generator, a headless editing session, replica sync and the checks
//! every document must pass.

mod check;
pub mod fuzz;
mod rng;
mod session;

pub use check::{assert_valid, fingerprint, problems, reopened, table_problems};
pub use rng::Rng;
pub use session::{Session, flat_paragraphs, registry, sync, sync_all};

/// Text pieces that stress grapheme handling: combining marks, joined
/// emoji, flags, CJK, Hangul and right-to-left script.
pub const PIECES: &[&str] = &[
    "a",
    "word ",
    "e\u{301}",
    "\u{1F469}\u{200D}\u{1F469}\u{200D}\u{1F467}",
    "\u{1F1EB}\u{1F1F7}",
    "\u{6F22}\u{5B57}",
    "\u{D55C}\u{AD6D}",
    "\u{5E9}\u{5DC}\u{5D5}\u{5DD}",
    "\u{1F44D}\u{1F3FD}",
    " ",
    "z",
];
