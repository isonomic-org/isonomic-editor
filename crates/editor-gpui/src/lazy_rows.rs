// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading table cells as the view needs them (B36). Opening a document
//! reads no cell: before each frame the view reads the table rows it is
//! about to draw, and while rows are left it reads a bounded slice more
//! after each frame, until every table is read. A row the frame asked
//! for that was not read in time is drawn as a skeleton and read before
//! the next one.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use editor_model::{BlockId, RowId};
use ui::{Context, Window};

use crate::flat::Flat;
use crate::state::EditorState;
use crate::view::EditorView;

/// Table rows a frame drew before their cells were read.
pub type Missed = Rc<RefCell<Vec<(BlockId, RowId)>>>;

/// About how many cell objects one slice of the background read takes:
/// a few milliseconds, so a frame is not held up.
pub const IDLE_BUDGET: usize = 500;
/// Rows read past what the last frame drew, each way, so that a scroll
/// finds them read.
const OVERSCAN_ROWS: usize = 40;

impl EditorView {
    /// Before a frame: reads the cells of the table rows it is about to
    /// draw, from the rows the last frame drew, the top of the list, a
    /// screenful under it and the row of the head, plus those the last
    /// frame drew before they were read.
    pub(crate) fn read_ahead(&mut self, order: &[Flat], window: &Window, cx: &mut Context<Self>) {
        let missed = std::mem::take(&mut *self.missed.borrow_mut());
        if !self.state.read(cx).store().pending() || order.is_empty() {
            return;
        }
        let top = self.list.logical_scroll_top().item_ix;
        let screen = (window.viewport_size().height / window.line_height()).ceil() as usize;
        let (first, last) = {
            let drawn = self.drawn.borrow();
            let first = drawn.keys().next().map_or(top, |(ix, _)| *ix).min(top);
            let last = drawn.keys().next_back().map_or(top, |(ix, _)| *ix).max(top + screen);
            (first, last)
        };
        let from = first.saturating_sub(OVERSCAN_ROWS).min(order.len());
        let to = last.saturating_add(OVERSCAN_ROWS).min(order.len());
        let mut wanted: BTreeMap<BlockId, Vec<RowId>> = BTreeMap::new();
        let rows = order[from..to].iter().filter_map(|flat| Some((flat.block, flat.row?)));
        let head = self.state.read(cx).selection().clone();
        let head = match head {
            editor_model::Selection::CellText { table, cell, .. } => Some((table, cell.row)),
            _ => None,
        };
        let store = self.state.read(cx).store();
        for (table, row) in rows.chain(missed).chain(head) {
            if store.row_pending(table, row) {
                wanted.entry(table).or_default().push(row);
            }
        }
        if wanted.is_empty() {
            return;
        }
        self.state.update(cx, |state, _| {
            for (table, rows) in wanted {
                state.store.read_rows(table, &rows);
            }
            state.settle();
            state.refind_read();
        });
    }

    /// After a frame: while rows are not read, reads one more slice of
    /// them on the next turn of the event loop, and draws again, which
    /// asks for the next slice. The reading so goes on a slice a frame
    /// and stops when every table is read; it needs no timer.
    pub(crate) fn read_idle(&mut self, cx: &mut Context<Self>) {
        if self.idle.is_some() || self.reads_held || !self.state.read(cx).store().pending() {
            return;
        }
        self.idle = Some(cx.spawn(async move |this, cx| {
            let _ = this.update(cx, |this, cx| {
                this.idle = None;
                // Draws again while anything is left, also after a slice
                // that read nothing that shows (cleared cells), so the
                // next frame asks for the next slice.
                if this.state.update(cx, |state, _| state.read_slice(IDLE_BUDGET)) {
                    cx.notify();
                }
            });
        }));
    }

    /// Holds the background read back, or lets it go on: for tests that
    /// look at a document whose cells are not all read yet. The rows a
    /// frame draws are read all the same.
    #[doc(hidden)]
    pub fn hold_background_reads(&mut self, hold: bool, cx: &mut Context<Self>) {
        self.reads_held = hold;
        cx.notify();
    }

    /// Whether table rows are still waiting to be read in the
    /// background. For tests.
    #[doc(hidden)]
    pub fn reading_cells(&self, cx: &ui::App) -> bool {
        self.state.read(cx).store().pending()
    }
}

impl EditorState {
    /// Reads about `budget` more cell objects of rows not read yet;
    /// whether anything came in or is still left to read.
    pub(crate) fn read_slice(&mut self, budget: usize) -> bool {
        let changes = self.store.read_more(budget);
        let read = !changes.is_empty();
        if read {
            // A cell read can turn out held back, which takes no caret.
            self.settle();
        }
        if read || self.find.as_ref().is_some_and(|find| !find.complete()) {
            // What was read is searched too, and the last slice makes
            // the search complete.
            self.refind_read();
        }
        read || self.store.pending()
    }

    /// Reads every row of the tables in or under `blocks` that is not
    /// read yet, before they are copied, duplicated or exported whole.
    pub(crate) fn read_tables_in(&mut self, blocks: &[BlockId]) {
        if !self.store.pending() {
            return;
        }
        let doc = self.snapshot();
        let mut read = false;
        for id in blocks.iter().flat_map(|id| doc.subtree(*id)) {
            if self.store.table_pending(id) {
                self.store.read_table(id);
                read = true;
            }
        }
        if read {
            self.settle();
        }
    }

    /// The tables the selection takes in whole, or is in: its table, the
    /// tables among its blocks, or those a text selection crosses.
    fn selected_tables(&self) -> Vec<BlockId> {
        let doc = self.snapshot();
        let blocks = match &self.selection {
            editor_model::Selection::Blocks(blocks) => blocks.clone(),
            editor_model::Selection::Text { .. } => tables_between(&doc, &self.selection),
            selection => selection.table().into_iter().collect(),
        };
        let tables = blocks.iter().flat_map(|id| doc.subtree(*id));
        tables.filter(|id| crate::flat::drawn_table(&doc, *id).is_some()).collect()
    }

    /// Reads what the selection takes in, as copy, cut and the commands
    /// over cells and blocks need.
    pub(crate) fn read_selected(&mut self) {
        if self.store.pending() {
            let tables = self.selected_tables();
            self.read_tables_in(&tables);
        }
    }

    /// The document to copy the selection from: the snapshot, or the
    /// whole document while a table it takes in has rows not read.
    pub(crate) fn selection_document(&self) -> editor_model::Document {
        let pending = self.store.pending()
            && self.selected_tables().iter().any(|id| self.store.table_pending(*id));
        if pending { self.document() } else { self.snapshot() }
    }

    /// Reads every cell not read yet, as finding in the whole document
    /// needs.
    pub(crate) fn read_every_cell(&mut self) {
        if self.store.pending() {
            self.store.read_all();
            self.settle();
            self.refind();
        }
    }
}

/// The tables a text selection crosses: those between its ends in
/// document order, which it takes in whole (B37).
pub(crate) fn tables_between(
    doc: &editor_model::Document,
    selection: &editor_model::Selection,
) -> Vec<BlockId> {
    let editor_model::Selection::Text { anchor, head } = selection else { return Vec::new() };
    let flat = doc.flat();
    let place = |id: BlockId| flat.iter().position(|at| *at == id);
    let (Some(a), Some(b)) = (place(anchor.block), place(head.block)) else { return Vec::new() };
    let (from, to) = (a.min(b), a.max(b));
    flat[from..=to]
        .iter()
        .copied()
        .filter(|id| crate::flat::drawn_table(doc, *id).is_some())
        .collect()
}
