// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading a Markdown pipe table (B40) into a table block, held to the
//! limits of B35: a table past one is read as code blocks holding its
//! lines, so nothing is dropped.

use editor_model::{
    BlockDraft, CellKey, Column, ContentKind, InlineText, TableDraft, is_grapheme_boundary, kinds,
    prev_grapheme,
};

use crate::markdown_in::{Reader, dedent};
use crate::pipe;

/// The type a pipe table is read as.
pub(crate) const TABLE: &str = "table";

/// How far a line is indented: spaces and tabs, a tab to the next
/// multiple of 4.
pub(crate) fn indent_of(line: &str) -> usize {
    let body = line.trim_start_matches([' ', '\t']);
    line[..line.len() - body.len()]
        .bytes()
        .fold(0, |col, byte| if byte == b'\t' { col + 4 - col % 4 } else { col + 1 })
}

/// `text` cut to `bytes` on a grapheme boundary; whether it was.
fn cut(text: InlineText, bytes: usize) -> (InlineText, bool) {
    let source = text.text();
    if source.len() <= bytes {
        return (text, false);
    }
    let mut end = bytes;
    while !source.is_char_boundary(end) {
        end -= 1;
    }
    if !is_grapheme_boundary(source, end) {
        end = prev_grapheme(source, end);
    }
    (text.slice(0..end), true)
}

impl Reader<'_> {
    /// Whether pipe tables are read: the registry has a table type.
    pub(crate) fn reads_tables(&self) -> bool {
        self.doc.registry().content(&editor_model::BlockKind::new(TABLE)) == ContentKind::Table
    }

    /// The open list item a block indented by `indent` goes under: the
    /// last one indented less, at most as deep as the depth limit
    /// allows. The items it closes are closed.
    pub(crate) fn nest(&mut self, indent: usize) -> Option<editor_model::BlockId> {
        while self.lists.last().is_some_and(|(open, _)| *open >= indent) {
            self.lists.pop();
        }
        self.lists.truncate(self.doc.limits().depth.saturating_sub(1));
        self.lists.last().map(|(_, id)| *id)
    }

    /// Reads the lines of a pipe table, header and delimiter row first,
    /// as a table nested under the open list item it is indented past.
    pub(crate) fn table(&mut self, lines: &[&str]) {
        let parent = self.nest(indent_of(lines[0]));
        match self.table_draft(lines) {
            Some((draft, shortened)) => {
                let block = BlockDraft::new(self.fresh(), TABLE).table(draft);
                let id = block.id;
                if self.add(parent, block).is_some() && shortened {
                    self.cut.push(id);
                }
            }
            None => self.table_as_code(parent, lines),
        }
    }

    /// The table, with each cell's text cut to its limits; `None` when
    /// it is past the row, column or a cell limit.
    fn table_draft(&mut self, lines: &[&str]) -> Option<(TableDraft, bool)> {
        let read = pipe::parse(lines)?;
        let limits = self.doc.limits().clone();
        if read.rows.len() > limits.table_rows || read.aligns.len() > limits.table_columns {
            return None;
        }
        let columns: Vec<Column> = read
            .aligns
            .iter()
            .map(|align| {
                let mut column = Column::new(self.ids.next_column());
                column.align = *align;
                column
            })
            .collect();
        let mut draft = TableDraft::new(Vec::with_capacity(read.rows.len()), columns);
        let mut shortened = false;
        for cells in read.rows {
            let row = self.ids.next_row();
            draft.rows.push(row);
            for (column, text) in draft.columns.iter().zip(cells) {
                if text.is_empty() {
                    continue;
                }
                let (mut text, was_cut) = cut(text, limits.cell_text_bytes);
                if text.runs().len() > limits.cell_runs {
                    text = InlineText::plain(text.text());
                }
                shortened |= was_cut;
                draft.cells.push((CellKey::new(row, column.id), text));
            }
        }
        let filled = draft.filled();
        if filled > limits.table_cells
            || self.doc.filled_cells().saturating_add(filled) > limits.document_cells
        {
            return None;
        }
        Some((draft, shortened))
    }

    /// A table past a limit, as code blocks holding its lines: as many
    /// lines in each as its text limit takes, split at a line end.
    fn table_as_code(&mut self, parent: Option<editor_model::BlockId>, lines: &[&str]) {
        let pad = lines[0].len() - lines[0].trim_ascii_start().len();
        let most = self.doc.limits().text_bytes;
        let mut text = String::new();
        for line in lines.iter().map(|line| dedent(line, pad)) {
            let more = usize::from(!text.is_empty()) + line.len();
            if !text.is_empty() && text.len() + more > most {
                self.code(parent, std::mem::take(&mut text));
            }
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(line);
        }
        self.code(parent, text);
    }

    fn code(&mut self, parent: Option<editor_model::BlockId>, text: String) {
        let block = BlockDraft::new(self.fresh(), kinds::CODE).text(InlineText::plain(&text));
        self.add(parent, block);
    }
}
