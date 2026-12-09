// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Writing a table as a Markdown pipe table (B40), and the rule for
//! when a table fits that form in the lossless mode.

use editor_model::{Align, Block, CellKey, InlineText, PropValue, Table};

use crate::markdown::inline;
use crate::pipe;

/// A cell as it is written between its pipes: inline Markdown with
/// every pipe escaped, code spans included, and in the readable mode a
/// line break as `<br>`.
fn cell(text: &InlineText, readable: bool) -> String {
    let written = inline(text).replace('|', "\\|");
    if readable { written.replace('\n', "<br>") } else { written }
}

fn delimiter(align: Option<Align>) -> &'static str {
    match align {
        None => "---",
        Some(Align::Left) => ":---",
        Some(Align::Center) => ":---:",
        Some(Align::Right) => "---:",
        Some(_) => "---",
    }
}

fn row_line(cells: impl Iterator<Item = String>) -> String {
    let mut line = String::from("|");
    for cell in cells {
        if !cell.is_empty() {
            line.push(' ');
            line.push_str(&cell);
            line.push(' ');
        }
        line.push('|');
    }
    line
}

/// The pipe form of a table with at least one row and one column: the
/// first row as the header, then the delimiter row, then the others.
pub(crate) fn lines(table: &Table, readable: bool) -> Vec<String> {
    let columns = table.columns();
    let empty = &InlineText::new();
    let row = |row| {
        row_line(columns.iter().map(move |column| {
            let text = table.cell(CellKey::new(row, column.id)).unwrap_or(empty);
            cell(text, readable)
        }))
    };
    let mut out = Vec::with_capacity(table.rows().len() + 1);
    let mut rows = table.rows().iter();
    if let Some(first) = rows.next() {
        out.push(row(*first));
        out.push(row_line(columns.iter().map(|column| delimiter(column.align).to_owned())));
    }
    out.extend(rows.map(|id| row(*id)));
    out
}

/// Whether a property of a table is one the pipe form gives back: a
/// header row, and no header column.
fn given_back(key: &str, value: &PropValue) -> bool {
    matches!(
        (key, value),
        ("header_row", PropValue::Bool(true)) | ("header_column", PropValue::Bool(false))
    )
}

/// Whether the table can never read back from its pipe form: a pipe
/// table always has a header row and no header column, holds a row and
/// a column at least, is read as a `table`, and keeps no width, no line break, no tune, no
/// other property and no block under it.
fn never_fits(block: &Block, table: &Table) -> bool {
    // A pipe table reads back as a `table`, whatever type held it.
    !block.kind.is(crate::markdown_table_in::TABLE)
        || table.rows().is_empty()
        || table.columns().is_empty()
        || !block.children.is_empty()
        || !block.tunes.is_empty()
        || block.props.iter().any(|(key, value)| !given_back(key, value))
        || table.columns().iter().any(|column| column.width.is_some())
        || table.filled_cells().iter().any(|(_, text)| text.text().contains('\n'))
}

/// The pipe form of a table in the lossless mode, when it fits: when
/// reading it gives the same table but for its IDs. `None` when it
/// does not, and the table is written as canonical JSON instead.
pub(crate) fn fitting(block: &Block, table: &Table) -> Option<Vec<String>> {
    if never_fits(block, table) {
        return None;
    }
    let written = lines(table, false);
    let refs: Vec<&str> = written.iter().map(String::as_str).collect();
    let read = pipe::parse(&refs, (usize::MAX, usize::MAX))?;
    let aligns = table.columns().iter().map(|column| column.align);
    if !read.aligns.iter().copied().eq(aligns) || read.rows.len() != table.rows().len() {
        return None;
    }
    for (at, row) in table.rows().iter().enumerate() {
        for (index, column) in table.columns().iter().enumerate() {
            let held = table.cell(CellKey::new(*row, column.id)).filter(|text| !text.is_empty());
            if held != read.cell(at, index) {
                return None;
            }
        }
    }
    Some(written)
}

/// The lines a table is written as: in the readable mode its pipe
/// form, none for an empty table; in the lossless mode its pipe form
/// when it fits, else `None`, and it is written as canonical JSON.
pub(crate) fn written(block: &Block, table: &Table, readable: bool) -> Option<Vec<String>> {
    if !readable {
        return fitting(block, table);
    }
    if table.rows().is_empty() || table.columns().is_empty() {
        return Some(Vec::new());
    }
    Some(lines(table, true))
}
