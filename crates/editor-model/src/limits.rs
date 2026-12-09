// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

/// Bounds enforced on every document, whatever its source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limits {
    pub blocks: usize,
    pub depth: usize,
    pub text_bytes: usize,
    pub runs: usize,
    pub props: usize,
    pub paste_bytes: usize,
    /// How many times its content limits a block that another replica
    /// or loaded bytes took past one may hold. A block past that is
    /// left out of the document, with what is under it.
    pub ceiling: usize,
    /// How deep a property, tune or atom attribute value may nest: a
    /// list or map counts one level more than its deepest item, any
    /// other value none. A store holds it to at most 255.
    pub value_depth: usize,
    /// Rows per table.
    pub table_rows: usize,
    /// Columns per table.
    pub table_columns: usize,
    /// Cells with text per table.
    pub table_cells: usize,
    /// Cells with text per document, over all its tables.
    pub document_cells: usize,
    /// Bytes of text per cell.
    pub cell_text_bytes: usize,
    /// Runs of marks per cell.
    pub cell_runs: usize,
    /// How deep an atom attribute value inside a cell may nest.
    pub cell_value_depth: usize,
    /// Cell objects a table's replica may hold, empty and orphaned ones
    /// included, before a store refuses a cell's first edit made here.
    /// A table whose replica holds more than twice this is left out of
    /// the document.
    pub table_cell_objects: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl Limits {
    /// The default limits, for use in constants:
    /// `Limits { text_bytes: 16, ..Limits::DEFAULT }`.
    pub const DEFAULT: Self = Self {
        blocks: 50_000,
        depth: 32,
        text_bytes: 1 << 20,
        runs: 10_000,
        props: 256,
        paste_bytes: 16 << 20,
        ceiling: 4,
        value_depth: 64,
        table_rows: 10_000,
        table_columns: 200,
        table_cells: 50_000,
        document_cells: 200_000,
        cell_text_bytes: 64 << 10,
        cell_runs: 1_000,
        cell_value_depth: 32,
        table_cell_objects: 200_000,
    };

    /// The most text a block taken in from elsewhere may hold.
    pub fn held_text_bytes(&self) -> usize {
        self.text_bytes.saturating_mul(self.ceiling.max(1))
    }

    /// The most runs of marks a block taken in from elsewhere may hold.
    pub fn held_runs(&self) -> usize {
        self.runs.saturating_mul(self.ceiling.max(1))
    }

    /// The most cell objects a table's replica may hold and still be
    /// read.
    pub fn held_cell_objects(&self) -> usize {
        self.table_cell_objects.saturating_mul(2)
    }

    /// The most properties, or tunes, a block taken in from elsewhere
    /// may hold.
    pub fn held_props(&self) -> usize {
        self.props.saturating_mul(self.ceiling.max(1))
    }
}
