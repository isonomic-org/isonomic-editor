// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a table's columns sit (B38). A column with a width is that
//! many rems wide; the others share what is left of the row equally and
//! are never narrower than the default column width. Each column's place
//! is the sum of the widths before it, so the columns in view are found
//! in one pass over at most 200 numbers, with nothing measured.

use std::ops::Range;

use editor_model::Column;

/// The narrowest a column without a width of its own is drawn, in rems.
pub(crate) const COLUMN_REMS: f32 = 6.;

/// Columns built past each side of the part of the row in view.
pub(crate) const OVERSCAN: usize = 1;

/// The places and widths of a table's columns, in pixels.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Columns {
    starts: Vec<f32>,
    widths: Vec<f32>,
    total: f32,
}

impl Columns {
    /// Lays out `columns` in a row `available` pixels wide, at `rem`
    /// pixels to the rem.
    pub fn new(columns: &[Column], available: f32, rem: f32) -> Self {
        let rem = rem.max(0.);
        let available = available.max(0.);
        let set: f32 =
            columns.iter().filter_map(|column| column.width).map(|w| w as f32 * rem).sum();
        let unset = columns.iter().filter(|column| column.width.is_none()).count();
        let least = COLUMN_REMS * rem;
        let share = match unset {
            0 => 0.,
            n => ((available - set) / n as f32).max(least),
        };
        let mut starts = Vec::with_capacity(columns.len());
        let mut widths = Vec::with_capacity(columns.len());
        let mut total = 0.;
        for column in columns {
            let width = column.width.map_or(share, |width| width as f32 * rem);
            starts.push(total);
            widths.push(width);
            total += width;
        }
        Self { starts, widths, total }
    }

    pub fn len(&self) -> usize {
        self.widths.len()
    }

    /// The width of every column together.
    pub fn total(&self) -> f32 {
        self.total
    }

    /// Where column `ix` starts, from the table's left edge.
    pub fn start(&self, ix: usize) -> f32 {
        self.starts.get(ix).copied().unwrap_or(self.total)
    }

    pub fn width(&self, ix: usize) -> f32 {
        self.widths.get(ix).copied().unwrap_or(0.)
    }

    /// The furthest the table scrolls sideways in a row `viewport` wide.
    pub fn max_offset(&self, viewport: f32) -> f32 {
        (self.total - viewport.max(0.)).max(0.)
    }

    /// The columns that cross the part of the row from `offset` to
    /// `offset + viewport`, with [`OVERSCAN`] more each side.
    pub fn window(&self, offset: f32, viewport: f32) -> Range<usize> {
        let (left, right) = (offset, offset + viewport.max(0.));
        let mut first = None;
        let mut end = 0;
        for ix in 0..self.len() {
            let (start, end_x) = (self.starts[ix], self.starts[ix] + self.widths[ix]);
            if end_x > left && start < right {
                first.get_or_insert(ix);
                end = ix + 1;
            }
            if start >= right {
                break;
            }
        }
        let Some(first) = first else { return 0..0 };
        first.saturating_sub(OVERSCAN)..(end + OVERSCAN).min(self.len())
    }

    /// The offset that brings column `ix` into a row `viewport` wide,
    /// moving as little as it can from `offset`.
    pub fn reveal(&self, ix: usize, offset: f32, viewport: f32) -> f32 {
        let (start, end) = (self.start(ix), self.start(ix) + self.width(ix));
        let offset = if start < offset {
            start
        } else if end > offset + viewport {
            // A column wider than the row shows its start.
            (end - viewport).min(start)
        } else {
            offset
        };
        offset.clamp(0., self.max_offset(viewport))
    }
}

#[cfg(test)]
mod tests {
    use editor_model::{Column, ColumnId};

    use super::*;

    fn columns(widths: &[Option<f64>]) -> Vec<Column> {
        let make = |(ix, width): (usize, &Option<f64>)| {
            let mut column = Column::new(ColumnId(ix as u128 + 1));
            column.width = *width;
            column
        };
        widths.iter().enumerate().map(make).collect()
    }

    #[test]
    fn a_set_width_is_that_many_rems_and_the_others_share_the_rest() {
        let layout = Columns::new(&columns(&[Some(10.), None, None]), 1000., 10.);
        assert_eq!(layout.width(0), 100.);
        assert_eq!(layout.width(1), 450.);
        assert_eq!(layout.width(2), 450.);
        assert_eq!(layout.start(2), 550.);
        assert_eq!(layout.total(), 1000.);
        assert_eq!(layout.max_offset(1000.), 0.);
    }

    #[test]
    fn shared_columns_keep_the_default_width_and_the_table_scrolls() {
        let layout = Columns::new(&columns(&[None; 20]), 500., 10.);
        assert_eq!(layout.width(7), COLUMN_REMS * 10.);
        assert_eq!(layout.total(), 20. * 60.);
        assert_eq!(layout.max_offset(500.), 1200. - 500.);
        // Set widths past the row also scroll, and nothing is shared.
        let layout = Columns::new(&columns(&[Some(60.), Some(60.)]), 500., 10.);
        assert_eq!(layout.total(), 1200.);
    }

    #[test]
    fn the_window_is_the_columns_in_view_and_one_more_each_side() {
        let layout = Columns::new(&columns(&[None; 200]), 300., 10.);
        // 60 pixels a column: 300 pixels show five.
        assert_eq!(layout.window(0., 300.), 0..6);
        assert_eq!(layout.window(600., 300.), 9..16);
        assert_eq!(layout.window(630., 300.), 9..17);
        assert_eq!(layout.window(60. * 199., 300.), 198..200);
        assert_eq!(Columns::new(&[], 300., 10.).window(0., 300.), 0..0);
        assert_eq!(layout.window(0., 0.), 0..0);
    }

    #[test]
    fn reveal_moves_as_little_as_it_can() {
        let layout = Columns::new(&columns(&[None; 10]), 300., 10.);
        assert_eq!(layout.reveal(2, 0., 300.), 0.);
        assert_eq!(layout.reveal(7, 0., 300.), 480. - 300.);
        assert_eq!(layout.reveal(1, 180., 300.), 60.);
        assert_eq!(layout.reveal(9, 0., 300.), 300.);
        // A column wider than the row shows its start.
        let layout = Columns::new(&columns(&[None, Some(50.)]), 300., 10.);
        assert_eq!(layout.reveal(1, 0., 300.), 60.);
    }

    #[test]
    fn odd_sizes_lay_out_without_trouble() {
        let layout = Columns::new(&columns(&[None, None]), -5., -1.);
        assert_eq!(layout.total(), 0.);
        assert_eq!(layout.window(0., 100.), 0..0);
        assert_eq!(layout.reveal(5, 10., 100.), 0.);
    }
}
