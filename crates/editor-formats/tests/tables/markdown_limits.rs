// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pipe tables read under the limits of B35: a table past a row,
//! column or cell limit is read as code blocks holding its lines, split
//! at line ends past a block's text limit; a cell's text is cut.

use editor_formats::{Imported, from_markdown_with_limits};
use editor_model::*;

use crate::support::*;

fn read(text: &str, limits: Limits) -> Imported {
    from_markdown_with_limits(text, tables(), &mut SeqIds::new(1), limits).unwrap()
}

/// A pipe table of `rows` body rows and `columns` columns, each cell
/// holding `cell`.
fn pipe_table(rows: usize, columns: usize, cell: &str) -> String {
    let line = |text: &str| format!("|{}\n", format!(" {text} |").repeat(columns));
    let mut out = line(cell) + &line("-");
    for _ in 0..rows {
        out.push_str(&line(cell));
    }
    out
}

fn codes(doc: &Document) -> Vec<String> {
    doc.flat()
        .into_iter()
        .filter_map(|id| doc.get(id))
        .filter(|block| block.kind.is(kinds::CODE))
        .map(|block| block.content.text().to_owned())
        .collect()
}

#[test]
fn a_table_past_the_row_or_column_limit_is_read_as_code() {
    let text = pipe_table(3, 2, "x");
    for limits in [
        Limits { table_rows: 3, ..Limits::default() },
        Limits { table_columns: 1, ..Limits::default() },
    ] {
        let doc = read(&text, limits).doc;
        assert_eq!(codes(&doc), [text.trim_end()], "the header row counts as a row");
        assert_eq!(doc.len(), 1);
    }
    let doc = read(&text, Limits { table_rows: 4, table_columns: 2, ..Limits::default() }).doc;
    assert_eq!(only_table(&doc).rows().len(), 4);
}

#[test]
fn a_table_past_a_cell_limit_is_read_as_code() {
    let text = pipe_table(2, 2, "x");
    let doc = read(&text, Limits { table_cells: 5, ..Limits::default() }).doc;
    assert_eq!(codes(&doc).len(), 1);
    let doc = read(&text, Limits { table_cells: 6, ..Limits::default() }).doc;
    assert_eq!(only_table(&doc).filled(), 6);
    // Two tables of six cells each; the document takes ten.
    let two = format!("{text}\n{text}");
    let doc = read(&two, Limits { document_cells: 10, ..Limits::default() }).doc;
    assert_eq!(doc.filled_cells(), 6);
    assert!(doc.get(doc.root()[0]).unwrap().content.table().is_some());
    assert_eq!(codes(&doc).len(), 1, "the second table");
}

#[test]
fn code_past_the_text_limit_is_split_at_line_ends() {
    let text = pipe_table(5, 2, "abc");
    let lines: Vec<&str> = text.lines().collect();
    let limits = Limits { table_rows: 2, text_bytes: lines[0].len() * 2 + 1, ..Limits::default() };
    let read = read(&text, limits);
    let codes = codes(&read.doc);
    assert_eq!(codes.len(), 4);
    assert_eq!(codes.join("\n"), text.trim_end(), "no line is cut or dropped");
    let lines: Vec<usize> = codes.iter().map(|code| code.lines().count()).collect();
    assert_eq!(lines, [2, 2, 2, 1]);
    assert!(read.cut.is_empty());
}

#[test]
fn indented_code_keeps_its_lines_without_the_indent() {
    let text = "- item\n  | a | b |\n  | - | - |\n  | 1 | 2 |\n";
    let doc = read(text, Limits { table_rows: 1, ..Limits::default() }).doc;
    let item = doc.root()[0];
    let code = doc.get(doc.children(Some(item))[0]).unwrap();
    assert_eq!(code.content.text(), "| a | b |\n| - | - |\n| 1 | 2 |");
}

#[test]
fn a_cell_past_its_text_limit_is_cut_on_a_grapheme_boundary() {
    let text = "| e\u{301}e\u{301} | b |\n| - | - |\n";
    let read = read(text, Limits { cell_text_bytes: 4, ..Limits::default() });
    let table = only_table(&read.doc);
    assert_eq!(texts(table), [["e\u{301}", "b"]]);
    assert_eq!(read.cut, [read.doc.root()[0]]);
}

#[test]
fn a_cell_past_its_mark_limit_keeps_its_text_without_marks() {
    let text = "| *a* *b* *c* |\n| - |\n";
    let read = read(text, Limits { cell_runs: 2, ..Limits::default() });
    let table = only_table(&read.doc);
    let cell = table.cell(CellKey::new(table.rows()[0], table.columns()[0].id)).unwrap();
    assert_eq!(cell.text(), "a b c");
    assert_eq!(cell.runs().len(), 1);
}

#[test]
fn a_fence_longer_than_a_block_s_text_reads_back_as_the_table() {
    let limits = Limits { text_bytes: 64, ..Limits::default() };
    let props = [("header_row", PropValue::Bool(false))];
    let doc =
        grid_doc(&[&["some words", "more words"], &["and more", "still more"]], columns(2), &props);
    let text = editor_formats::to_markdown(&doc);
    assert!(text.starts_with("```isonomic:table") && text.len() > 4 * 64);
    let read = read(&text, limits);
    assert_eq!(texts(only_table(&read.doc)), texts(table(&doc, TABLE)));
    assert!(read.cut.is_empty());
}

/// A header and a delimiter row of `columns` cells, then `rows` lines
/// of one pipe each: a table whose cells, filled out to the header,
/// would be `columns` times `rows`.
fn wide(columns: usize, rows: usize) -> String {
    format!("{}\n{}\n{}", "a|".repeat(columns), "-|".repeat(columns), "|\n".repeat(rows))
}

#[test]
fn a_wide_table_of_short_rows_is_read_as_code_without_filling_its_cells() {
    // About 200 KB: filled out, a billion cells, which could not be read.
    let text = wide(33_000, 33_000);
    assert!(text.len() > 190_000);
    let doc = read(&text, Limits::default()).doc;
    let code = codes(&doc);
    assert_eq!(code.len(), 1);
    assert_eq!(code[0], text.trim_end());
    // Within the column limit and past the row limit, likewise.
    let text = wide(200, 20_000);
    let doc = read(&text, Limits::default()).doc;
    assert_eq!(codes(&doc).len(), 1);
    // Within both, the short rows hold no cells.
    let text = wide(200, 9_000);
    let doc = read(&text, Limits::default()).doc;
    let table = only_table(&doc);
    assert_eq!((table.rows().len(), table.columns().len(), table.filled()), (9_001, 200, 200));
}
