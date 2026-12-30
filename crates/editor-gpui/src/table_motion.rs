// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Up and Down in and around a table (B37). In a cell the caret moves
//! by the cell's lines; on its first or last line it goes to the cell
//! above or below, at the same horizontal place, and past the table's
//! edge to the block above or below. From a block's first or last line
//! next to a table it goes into the table's last or first row, in the
//! cell under it. Where a cell is not drawn, the place is the one the
//! pure key gives.

use editor_commands as cmd;
use editor_commands::Toward;
use editor_model::{CellKey, Selection};
use ui::base::text::editor_host::LeafGeometry;
use ui::{App, Context, Pixels, point};

use crate::view::EditorView;

impl EditorView {
    /// Up or Down with the selection in a table, or from a block's edge
    /// line into a table beside it. `false` when the key is not the
    /// table's.
    pub(crate) fn vertically_in_table(&mut self, down: bool, cx: &mut Context<Self>) -> bool {
        let (doc, selection) = {
            let state = self.state.read(cx);
            (state.snapshot(), state.selection().clone())
        };
        let toward = if down { Toward::Down } else { Toward::Up };
        match selection {
            Selection::Cells { .. } => {
                if let Some(next) = cmd::table_step_cells(&doc, &selection, toward) {
                    self.state.update(cx, |state, cx| state.select(next, cx));
                }
                true
            }
            Selection::CellText { table, cell, head, .. } => {
                let caret = Selection::cell_caret(table, cell, head);
                let key = self.keys.borrow().get_cell(table, cell);
                let aim = key.and_then(|key| self.aim(key, head, down, cx));
                match aim {
                    // Another line of the same cell.
                    Some((x, Some(y))) => {
                        let index = self.index_in(key, x, y);
                        self.state.update(cx, |state, cx| state.click_cell(table, cell, index, cx));
                        self.keep_aimed(point(x, y), cx);
                    }
                    aim => {
                        if let Some(to) = cmd::table_leave_cell(&doc, &caret, toward) {
                            self.place(to, aim.map(|(x, _)| x), down, cx);
                        }
                    }
                }
                true
            }
            Selection::Text { anchor, head } if anchor == head => {
                let key = self.keys.borrow().get(head.block);
                let aim = key.and_then(|key| self.aim(key, head.offset, down, cx));
                if let Some((_, Some(_))) = aim {
                    return false;
                }
                let table = self.state.read(cx).table_beside(&doc, head.block, down);
                let Some(into) = table.and_then(|table| cmd::table_enter(&doc, table, toward))
                else {
                    return false;
                };
                self.place(into, aim.map(|(x, _)| x), down, cx);
                true
            }
            _ => false,
        }
    }

    /// Shift-Up and Shift-Down with the selection in a table: a line more
    /// of the cell's text, or from its first or last line the cells from
    /// there; with cells selected, the head cell moves. `false` when the
    /// selection is not in a table.
    pub(crate) fn extend_vertically_in_table(
        &mut self,
        down: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let selection = self.state.read(cx).selection().clone();
        let toward = if down { Toward::Down } else { Toward::Up };
        match selection {
            Selection::Cells { .. } => {}
            Selection::CellText { table, cell, head, .. } => {
                let key = self.keys.borrow().get_cell(table, cell);
                if let Some((x, Some(y))) = key.and_then(|key| self.aim(key, head, down, cx))
                    && let Some(index) = self.index_in(key, x, y)
                {
                    self.state.update(cx, |state, cx| state.extend_in_cell(index, cx));
                    self.keep_aimed(point(x, y), cx);
                    return true;
                }
            }
            _ => return false,
        }
        self.state.update(cx, |state, cx| state.extend_cells(toward, cx));
        true
    }

    /// Home and End, with or without Shift, in a cell: to the start or
    /// the end of the caret's line as the cell draws it, or of its text
    /// where the cell is not drawn.
    pub(crate) fn cell_line_edge(&mut self, end: bool, extend: bool, cx: &mut Context<Self>) {
        let Selection::CellText { table, cell, head, .. } = self.state.read(cx).selection().clone()
        else {
            return;
        };
        if let Some(row) = self.head_row(cx) {
            let index = if end { row.end } else { row.start };
            self.state.update(cx, |state, cx| match extend {
                true => state.extend_in_cell(index, cx),
                false => state.click_cell(table, cell, Some(index), cx),
            });
            return self.keep_side(end, cx);
        }
        let index = {
            let frame = self.frame.borrow();
            let key = self.keys.borrow().get_cell(table, cell);
            key.and_then(|key| frame.leaves.get(&key)).map(|leaf| {
                let at = leaf.position_for_caret(self.head_caret(head, leaf.len(), cx));
                let bounds = leaf.bounds();
                let x = if end { bounds.origin.x + bounds.size.width } else { bounds.origin.x };
                let aim = point(x, at.y + leaf.line_height() * 0.5);
                (leaf.index_for_position(aim), aim)
            })
        };
        self.state.update(cx, |state, cx| match (index, extend) {
            (Some((index, _)), true) => state.extend_in_cell(index, cx),
            (Some((index, _)), false) => state.click_cell(table, cell, Some(index), cx),
            (None, _) => state.move_to_edge(end, extend, cx),
        });
        if let Some((_, aim)) = index {
            self.keep_aimed(aim, cx);
        }
    }

    /// Where the caret at `offset` of leaf `key` is, across, and the
    /// height of the line above or below it when that line is in the
    /// same leaf.
    fn aim(
        &self,
        key: u64,
        offset: usize,
        down: bool,
        cx: &App,
    ) -> Option<(Pixels, Option<Pixels>)> {
        let frame = self.frame.borrow();
        let leaf = frame.leaves.get(&key)?;
        let at = leaf.position_for_caret(self.head_caret(offset, leaf.len(), cx));
        let line = leaf.line_height();
        let bounds = leaf.bounds();
        let y = if down { at.y + line * 1.5 } else { at.y - line * 0.5 };
        let inside = y >= bounds.origin.y && y < bounds.origin.y + bounds.size.height;
        Some((at.x, inside.then_some(y)))
    }

    /// The byte index under a point in leaf `key`.
    fn index_in(&self, key: Option<u64>, x: Pixels, y: Pixels) -> Option<usize> {
        let frame = self.frame.borrow();
        Some(frame.leaves.get(&key?)?.index_for_position(point(x, y)))
    }

    /// Puts the selection a key moved to at the horizontal place `x`: in
    /// a cell, in the cell of its row under `x`, on its first line going
    /// down and its last going up; in a block, on its first or last line.
    fn place(&mut self, to: Selection, x: Option<Pixels>, down: bool, cx: &mut Context<Self>) {
        let edge = |leaf: &LeafGeometry| {
            let (bounds, half) = (leaf.bounds(), leaf.line_height() * 0.5);
            if down { bounds.origin.y + half } else { bounds.origin.y + bounds.size.height - half }
        };
        match (&to, x) {
            (Selection::CellText { table, cell, .. }, Some(x)) => {
                let (table, row) = (*table, cell.row);
                let found = {
                    let doc = self.state.read(cx).snapshot();
                    let frame = self.frame.borrow();
                    let keys = self.keys.borrow();
                    let columns =
                        crate::flat::drawn_table(&doc, table).map(|t| t.columns().to_vec());
                    let drawn = columns.unwrap_or_default().into_iter().filter_map(|column| {
                        let cell = CellKey::new(row, column.id);
                        let leaf = frame.leaves.get(&keys.get_cell(table, cell)?)?;
                        let bounds = leaf.bounds();
                        let (left, right) = (bounds.origin.x, bounds.origin.x + bounds.size.width);
                        let off = if x < left {
                            left - x
                        } else if x > right {
                            x - right
                        } else {
                            Pixels::ZERO
                        };
                        let aim = point(x, edge(leaf));
                        Some((off, cell, leaf.index_for_position(aim), aim))
                    });
                    drawn.min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
                };
                match found {
                    Some((_, cell, index, aim)) => {
                        self.state.update(cx, |state, cx| {
                            state.click_cell(table, cell, Some(index), cx);
                        });
                        self.keep_aimed(aim, cx);
                    }
                    None => self.state.update(cx, |state, cx| state.select(to, cx)),
                }
            }
            (Selection::Text { head, .. }, Some(x)) => {
                let block = head.block;
                let index = {
                    let frame = self.frame.borrow();
                    let leaf = self
                        .keys
                        .borrow()
                        .get(block)
                        .and_then(|key| frame.leaves.get(&key).cloned());
                    leaf.map(|leaf| (leaf.index_for_position(point(x, edge(&leaf))), edge(&leaf)))
                };
                self.state.update(cx, |state, cx| {
                    let to = match index {
                        Some((index, _)) => {
                            let text = state.text_of(block);
                            let mut offset = index.min(text.len());
                            while !text.is_char_boundary(offset) {
                                offset -= 1;
                            }
                            Selection::caret(block, offset)
                        }
                        None => to,
                    };
                    state.select(to, cx);
                });
                if let Some((_, y)) = index {
                    self.keep_aimed(point(x, y), cx);
                }
            }
            _ => self.state.update(cx, |state, cx| state.select(to, cx)),
        }
    }
}
