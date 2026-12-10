// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The heights table cells were measured at (B38). A row is as tall as
//! its tallest cell at its column's width, and at least one line. Only
//! the cells in view are built, so each built cell's height is kept by
//! its revision and its width: a row keeps the height of a tall cell
//! that has scrolled out sideways, and scrolling back measures nothing
//! twice. A cell not built yet counts as one line until it is.

use std::collections::HashMap;

use editor_model::{BlockId, ColumnId, RowId};
use ui::base::text::editor_host::LeafGeometry;

use crate::table_scroll::RowKey;

/// Above this many kept heights, all are let go and cells are measured
/// again as they are built, so a long session's memory stays bounded.
const MOST_KEPT: usize = 200_000;

/// What a cell was measured at.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Measured {
    revision: u64,
    /// The column's width, as bits, so that equal widths compare equal.
    width: u32,
    height: f32,
}

/// A cell a frame built, to be measured once its leaf is drawn.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Built {
    pub table: BlockId,
    pub row: RowId,
    pub column: ColumnId,
    pub revision: u64,
    pub width: f32,
    pub leaf: u64,
}

#[derive(Default)]
pub(crate) struct Heights {
    rows: HashMap<RowKey, HashMap<ColumnId, Measured>>,
    kept: usize,
    built: Vec<Built>,
    /// The rem size and the line height, as bits, the kept heights were
    /// measured at.
    metrics: (u32, u32),
}

impl Heights {
    /// The rem size and line height of the frame to come. When either
    /// differs from what the kept heights were measured at, text wraps
    /// and stands differently: they are all let go, and every cell is
    /// measured again as it is built.
    pub fn set_metrics(&mut self, rem: f32, line: f32) {
        let metrics = (rem.to_bits(), line.to_bits());
        if metrics != self.metrics {
            self.metrics = metrics;
            self.rows.clear();
            self.built.clear();
            self.kept = 0;
        }
    }

    /// A cell this frame built.
    pub fn built(&mut self, built: Built) {
        self.built.push(built);
    }

    /// Measures the cells the last frame built from where their leaves
    /// were drawn; how many were not already known at that revision and
    /// width.
    pub fn measure(&mut self, leaves: &HashMap<u64, LeafGeometry>) -> usize {
        let mut measured = 0;
        for built in std::mem::take(&mut self.built) {
            let Some(leaf) = leaves.get(&built.leaf) else { continue };
            let width = built.width.to_bits();
            let cells = self.rows.entry((built.table, built.row)).or_default();
            let known = cells.get(&built.column);
            if known.is_some_and(|m| m.revision == built.revision && m.width == width) {
                continue;
            }
            let height = f32::from(leaf.bounds().size.height);
            if known.is_none() {
                self.kept += 1;
            }
            cells.insert(built.column, Measured { revision: built.revision, width, height });
            measured += 1;
        }
        if self.kept > MOST_KEPT {
            self.rows.clear();
            self.kept = 0;
        }
        measured
    }

    /// The tallest text in the row whose height is known at the cell's
    /// current revision and width, from `current`; zero when none is.
    pub fn tallest(&self, row: RowKey, current: impl Fn(ColumnId) -> Option<(u64, f32)>) -> f32 {
        let Some(cells) = self.rows.get(&row) else { return 0. };
        let mut tallest: f32 = 0.;
        for (column, measured) in cells {
            if let Some((revision, width)) = current(*column)
                && measured.revision == revision
                && measured.width == width.to_bits()
            {
                tallest = tallest.max(measured.height);
            }
        }
        tallest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_rem_size_or_line_height_lets_every_height_go() {
        let mut heights = Heights::default();
        heights.set_metrics(16., 24.);
        let row = (BlockId(1), RowId(2));
        let measured = Measured { revision: 3, width: 100f32.to_bits(), height: 90. };
        heights.rows.entry(row).or_default().insert(ColumnId(4), measured);
        let current = |_| Some((3, 100.));
        assert_eq!(heights.tallest(row, current), 90.);
        heights.set_metrics(16., 24.);
        assert_eq!(heights.tallest(row, current), 90., "the same metrics keep it");
        heights.set_metrics(12., 24.);
        assert_eq!(heights.tallest(row, current), 0., "a new rem size lets it go");
        heights.rows.entry(row).or_default().insert(ColumnId(4), measured);
        heights.set_metrics(12., 18.);
        assert_eq!(heights.tallest(row, current), 0., "so does a new line height");
    }
}
