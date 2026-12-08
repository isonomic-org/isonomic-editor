// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Seeded property tests: random edit sequences, undo and redo,
//! replicas that converge, round trips, scale, grapheme-heavy text and
//! content past the limits.

mod bytes;
mod convergence;
mod editing;
mod limits;
mod model;
mod scale;
mod unicode;
