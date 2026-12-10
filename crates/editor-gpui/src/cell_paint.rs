// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which cells the selection covers, for drawing (B37, B38): the cells
//! of a `Cells` selection, and every cell of a table that a text or a
//! block selection takes whole. Worked out once a frame, so a row asks
//! in constant time.

use std::collections::HashSet;

use editor_commands::selection_ranges;
use editor_model::{BlockId, CellKey, ColumnId, Document, RowId, Selection};

/// The cells drawn as selected this frame.
#[derive(Default)]
pub struct Painted {
    /// The selected cells' table, rows and columns.
    cells: Option<(BlockId, HashSet<RowId>, HashSet<ColumnId>)>,
    /// Tables selected whole, as blocks or inside a text selection.
    whole: HashSet<BlockId>,
}

impl Painted {
    pub fn new(doc: &Document, selection: &Selection) -> Self {
        let is_table = |id: &BlockId| doc.get(*id).is_some_and(|b| b.content.table().is_some());
        match selection {
            Selection::Cells { table, rows, columns } => Self {
                cells: Some((
                    *table,
                    rows.iter().copied().collect(),
                    columns.iter().copied().collect(),
                )),
                whole: HashSet::new(),
            },
            Selection::Blocks(blocks) => Self {
                cells: None,
                whole: blocks.iter().flat_map(|id| doc.subtree(*id)).filter(is_table).collect(),
            },
            Selection::Text { .. } => Self {
                cells: None,
                whole: selection_ranges(doc, selection)
                    .into_iter()
                    .map(|(id, _)| id)
                    .filter(is_table)
                    .collect(),
            },
            _ => Self::default(),
        }
    }

    /// Whether the cell is drawn as selected.
    pub fn selected(&self, table: BlockId, cell: CellKey) -> bool {
        if self.whole.contains(&table) {
            return true;
        }
        self.cells.as_ref().is_some_and(|(at, rows, columns)| {
            *at == table && rows.contains(&cell.row) && columns.contains(&cell.column)
        })
    }
}

impl crate::view::EditorView {
    /// Whether the cell is drawn as selected: under a `Cells` selection,
    /// or in a table a text or block selection takes whole.
    pub fn cell_shown_selected(&self, table: BlockId, cell: CellKey, cx: &ui::App) -> bool {
        let state = self.state.read(cx);
        Painted::new(&state.snapshot(), state.selection()).selected(table, cell)
    }
}
