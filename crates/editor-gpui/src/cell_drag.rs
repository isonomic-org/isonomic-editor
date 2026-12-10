// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pointer over a table (B37): which cell is under it, and a drag.
//! A drag from a cell selects text while it stays in that cell, the
//! cells from there to the one under the pointer once it reaches
//! another, and the table and the blocks up to the pointer once it
//! leaves the table. A text drag from outside a table takes the table
//! whole when it reaches it.

use std::collections::HashMap;

use editor_model::{BlockId, CellKey, RowId};
use ui::{Bounds, Context, Pixels, Point, Window};

use crate::view::EditorView;

/// How far around a cell's text the pointer still counts as over the
/// cell, in rems: its padding and border.
const CELL_REACH_REMS: f32 = 0.5;

/// A press in a cell that a drag goes on from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellPress {
    pub table: BlockId,
    pub cell: CellKey,
    /// Where the caret went in the cell's text.
    pub offset: usize,
}

/// The cell under the pointer and the byte index of its text there.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CellHit {
    pub table: BlockId,
    pub cell: CellKey,
    pub index: usize,
}

impl EditorView {
    /// The cell drawn under `at` in the last frame. A row counts from the
    /// top of its cells' text to the bottom of its tallest, with the
    /// cells' padding around; across a row, the cell nearest the pointer
    /// is taken, so a pointer left or right of the table is over its
    /// first or last cell. `None` above and below the table's rows.
    pub(crate) fn cell_under(&self, at: Point<Pixels>, window: &Window) -> Option<CellHit> {
        let reach = window.rem_size() * CELL_REACH_REMS;
        let frame = self.frame.borrow();
        let keys = self.keys.borrow();
        let cells: Vec<(BlockId, CellKey, Bounds<Pixels>, u64)> = frame
            .leaves
            .iter()
            .filter_map(|(key, leaf)| {
                let (table, cell) = keys.cell_of(*key)?;
                Some((table, cell, leaf.bounds(), *key))
            })
            .collect();
        let mut rows: HashMap<(BlockId, RowId), (Pixels, Pixels)> = HashMap::new();
        for (table, cell, bounds, _) in &cells {
            let (top, bottom) = (bounds.origin.y, bounds.origin.y + bounds.size.height);
            let span = rows.entry((*table, cell.row)).or_insert((top, bottom));
            span.0 = span.0.min(top);
            span.1 = span.1.max(bottom);
        }
        // The lowest row that starts above the pointer and reaches it.
        let row = rows
            .iter()
            .filter(|(_, (top, bottom))| *top - reach <= at.y && at.y <= *bottom + reach)
            .max_by(|a, b| a.1.0.partial_cmp(&b.1.0).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(row, _)| *row)?;
        let off = |bounds: &Bounds<Pixels>| {
            let (left, right) = (bounds.origin.x, bounds.origin.x + bounds.size.width);
            if at.x < left - reach {
                left - at.x
            } else if at.x > right + reach {
                at.x - right
            } else {
                Pixels::ZERO
            }
        };
        let (table, cell, _, key) =
            cells.into_iter().filter(|(table, cell, ..)| (*table, cell.row) == row).min_by(
                |a, b| off(&a.2).partial_cmp(&off(&b.2)).unwrap_or(std::cmp::Ordering::Equal),
            )?;
        let index = frame.leaves.get(&key)?.index_for_position(at);
        Some(CellHit { table, cell, index })
    }

    /// A drag from the cell pressed in, to `at`. `false` when no press
    /// in a cell is being dragged.
    pub(crate) fn drag_from_cell(
        &mut self,
        at: Point<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(press) = self.frame.borrow().cell_press else { return false };
        match self.cell_under(at, window) {
            Some(hit) if hit.table == press.table => self.state.update(cx, |state, cx| {
                if hit.cell == press.cell {
                    state.drag_in_cell(press, hit.index, cx);
                } else {
                    let doc = state.snapshot();
                    let cells =
                        editor_commands::cells_between(&doc, hit.table, press.cell, hit.cell);
                    if let Some(cells) = cells {
                        state.select(cells, cx);
                    }
                }
            }),
            hit => {
                // Out of the table: up to the block under the pointer.
                let to = hit.map(|hit| hit.table).or_else(|| Some(self.position_at(at, cx)?.block));
                if let Some(to) = to {
                    self.state.update(cx, |state, cx| state.drag_out_of_table(press.table, to, cx));
                }
            }
        }
        true
    }

    /// A text drag from outside a table that reached one of its cells:
    /// the selection takes the table whole. `false` when no cell is
    /// under `at`.
    pub(crate) fn drag_text_over_table(
        &mut self,
        at: Point<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(hit) = self.cell_under(at, window) else { return false };
        self.state.update(cx, |state, cx| state.extend_over_table(hit.table, cx));
        true
    }
}
