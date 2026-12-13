// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading an HTML table into a table block (B40), held to the limits
//! of B35. A table past one, or read where the registry has no table
//! type, becomes a paragraph per row with its cells' text between
//! tabs, so no text is lost. Blocks inside a cell, and a table inside
//! one, are read as words in the cell's text.

use editor_model::{
    Align, BlockDraft, CellKey, Column, ContentKind, InlineText, PropValue, TableDraft, width_fits,
};

use crate::html_in::{HtmlReader, Pending};
use crate::html_lex::{decode, style_value};
use crate::markdown_table_in::{TABLE, cut};
use crate::sanitize::attribute;

/// A cell read so far.
#[derive(Default)]
pub(crate) struct CellRead {
    text: Pending,
    header: bool,
    align: Option<Align>,
}

/// A table read so far.
#[derive(Default)]
pub(crate) struct TableRead {
    rows: Vec<Vec<CellRead>>,
    /// The cell being read, and whether a row is open for it.
    cell: Option<CellRead>,
    row_open: bool,
    /// Each column's width, as the table writer formats it.
    widths: Vec<Option<f64>>,
    /// Text outside any cell, such as a caption; it goes after the table.
    stray: Pending,
    /// How many tables are open inside the cell being read.
    pub(crate) nested: usize,
}

impl TableRead {
    fn end_cell(&mut self) {
        if let Some(cell) = self.cell.take() {
            if !self.row_open {
                self.rows.push(Vec::new());
                self.row_open = true;
            }
            if let Some(row) = self.rows.last_mut() {
                row.push(cell);
            }
        }
    }

    fn end_row(&mut self) {
        self.end_cell();
        self.row_open = false;
    }
}

/// A cell's alignment from its `style` or its old `align` attribute.
fn align_of(inside: &str) -> Option<Align> {
    let style = attribute(inside, "style").map(decode).unwrap_or_default();
    let named = style_value(&style, "text-align")
        .or_else(|| attribute(inside, "align").map(|a| a.trim().to_ascii_lowercase()))?;
    match named.as_str() {
        "left" | "start" => Some(Align::Left),
        "center" => Some(Align::Center),
        "right" | "end" => Some(Align::Right),
        _ => None,
    }
}

/// A column's width, only as the table writer formats it.
fn width_of(inside: &str) -> Option<f64> {
    let style = decode(attribute(inside, "style")?);
    let rem = style_value(&style, "width")?;
    let number = rem.strip_suffix("rem")?;
    let fine = number.len() <= 24 && number.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    number.parse::<f64>().ok().filter(|width| fine && width_fits(*width))
}

impl HtmlReader<'_> {
    pub(crate) fn in_table(&self) -> bool {
        !self.tables.is_empty()
    }

    /// Where text goes now: the cell being read, the text outside cells
    /// of the table being read, or the block being gathered.
    pub(crate) fn sink(&mut self) -> &mut Pending {
        match self.tables.last_mut() {
            Some(table) => match &mut table.cell {
                Some(cell) => &mut cell.text,
                None => &mut table.stray,
            },
            None => &mut self.pending,
        }
    }

    /// An opening tag of a table's parts. Whether it was one.
    pub(crate) fn table_part(&mut self, name: &str, inside: &str) -> bool {
        let Some(table) = self.tables.last_mut() else { return false };
        let part = matches!(name, "tr" | "td" | "th" | "thead" | "tbody" | "tfoot" | "col");
        if !part {
            return false;
        }
        if table.nested > 0 {
            self.sink().space = true;
            return true;
        }
        match name {
            "tr" => table.end_row(),
            "td" | "th" => {
                table.end_cell();
                let header = name == "th";
                table.cell =
                    Some(CellRead { header, align: align_of(inside), ..Default::default() });
            }
            "col" => table.widths.push(width_of(inside)),
            _ => table.end_row(),
        }
        true
    }

    /// A closing tag of a table's parts. Whether it was one.
    pub(crate) fn table_end_part(&mut self, name: &str) -> bool {
        let Some(table) = self.tables.last_mut() else { return false };
        if !matches!(name, "tr" | "td" | "th" | "thead" | "tbody" | "tfoot") {
            return false;
        }
        if table.nested > 0 {
            self.sink().space = true;
            return true;
        }
        match name {
            "td" | "th" => table.end_cell(),
            _ => table.end_row(),
        }
        true
    }

    /// The end of a `table` element: a table inside a cell ends as a
    /// word break; the table being read is made.
    pub(crate) fn end_table(&mut self) {
        let Some(table) = self.tables.last_mut() else { return };
        if table.nested > 0 {
            table.nested -= 1;
            self.sink().space = true;
            return;
        }
        table.end_row();
        let Some(mut table) = self.tables.pop() else { return };
        let stray = table.stray.take();
        let rows = std::mem::take(&mut table.rows);
        if !rows.is_empty() {
            self.make_table(rows, &table.widths);
        }
        if let Some(text) = stray {
            let parent = self.parent();
            self.make(parent, editor_model::kinds::PARAGRAPH, Vec::new(), text);
        }
    }

    fn make_table(&mut self, rows: Vec<Vec<CellRead>>, widths: &[Option<f64>]) {
        let parent = self.parent();
        let limits = self.reader.doc.limits().clone();
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        let tables = self.reader.doc.registry().content(&editor_model::BlockKind::new(TABLE))
            == ContentKind::Table;
        let fits = tables
            && columns > 0
            && rows.len() <= limits.table_rows
            && columns <= limits.table_columns;
        let read = fits.then(|| self.table_draft(&rows, columns, widths)).flatten();
        let Some((draft, shortened)) = read else {
            self.notes.note("table as text");
            for row in rows {
                let mut line = InlineText::new();
                for (index, mut cell) in row.into_iter().enumerate() {
                    if index > 0 {
                        line.append(&InlineText::plain("\t"));
                    }
                    line.append(&cell.text.take().unwrap_or_default());
                }
                self.make(parent, editor_model::kinds::PARAGRAPH, Vec::new(), line);
            }
            return;
        };
        let header_row = rows[0].iter().all(|cell| cell.header);
        let body = &rows[usize::from(header_row)..];
        let header_column =
            !body.is_empty() && body.iter().all(|row| row.first().is_some_and(|cell| cell.header));
        let block = BlockDraft::new(self.reader.fresh(), TABLE)
            .prop("header_row", PropValue::Bool(header_row))
            .prop("header_column", PropValue::Bool(header_column))
            .table(draft);
        let id = block.id;
        if self.reader.add(parent, block).is_some() && shortened {
            self.reader.cut.push(id);
        }
    }

    /// The table's draft, each cell cut to its limits; `None` past the
    /// limit on cells.
    fn table_draft(
        &mut self,
        rows: &[Vec<CellRead>],
        columns: usize,
        widths: &[Option<f64>],
    ) -> Option<(TableDraft, bool)> {
        let limits = self.reader.doc.limits().clone();
        let columns: Vec<Column> = (0..columns)
            .map(|at| {
                let mut column = Column::new(self.reader.ids.next_column());
                column.align = rows.iter().find_map(|row| row.get(at).and_then(|cell| cell.align));
                column.width = widths.get(at).copied().flatten();
                column
            })
            .collect();
        let mut draft = TableDraft::new(Vec::with_capacity(rows.len()), columns);
        let mut shortened = false;
        for cells in rows {
            let row = self.reader.ids.next_row();
            draft.rows.push(row);
            for (column, cell) in draft.columns.iter().zip(cells) {
                let text = cell.text.text.clone();
                // Trailing line breaks and spaces are never gathered.
                if text.is_empty() {
                    continue;
                }
                let (mut text, was_cut) = cut(text, limits.cell_text_bytes);
                if text.runs().len() > limits.cell_runs {
                    text = InlineText::plain(text.text());
                    self.notes.note("formatting");
                }
                shortened |= was_cut;
                draft.cells.push((CellKey::new(row, column.id), text));
            }
        }
        let filled = draft.filled();
        if filled > limits.table_cells
            || self.reader.doc.filled_cells().saturating_add(filled) > limits.document_cells
        {
            return None;
        }
        Some((draft, shortened))
    }
}
