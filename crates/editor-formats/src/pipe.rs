// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The grammar of a Markdown pipe table (B40), shared by the reader and
//! by the writer's check that a table reads back as written: cells
//! between unescaped pipes, the delimiter row, and a cell's text.

use std::ops::Range;

use editor_model::{Align, InlineText, Marks};

use crate::markdown_inline::parse_inline;

/// The positions of the unescaped pipes of `line`.
fn pipes(line: &str) -> Vec<usize> {
    let bytes = line.as_bytes();
    let (mut at, mut found) = (0, Vec::new());
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 2,
            b'|' => {
                found.push(at);
                at += 1;
            }
            _ => at += 1,
        }
    }
    found
}

/// Whether `line` holds an unescaped pipe.
pub(crate) fn has_pipe(line: &str) -> bool {
    !pipes(line).is_empty()
}

/// The byte ranges of the cells of `line`, without the whitespace
/// around it, between its unescaped pipes; a pipe at either end is an
/// outer pipe, with no cell beyond it. Ranges are into the trimmed
/// line, which is returned with them.
pub(crate) fn cells(line: &str) -> (&str, Vec<Range<usize>>) {
    let line = line.trim_ascii();
    let pipes = pipes(line);
    let mut ranges = Vec::with_capacity(pipes.len() + 1);
    let mut start = 0;
    for &at in &pipes {
        ranges.push(start..at);
        start = at + 1;
    }
    ranges.push(start..line.len());
    if pipes.first() == Some(&0) {
        ranges.remove(0);
    }
    if !ranges.is_empty() && pipes.last().is_some_and(|at| at + 1 == line.len()) {
        ranges.pop();
    }
    (line, ranges)
}

/// The alignment of each column when `line` is a delimiter row: cells
/// of hyphens with a colon at either end or both, and at least one
/// unescaped pipe.
pub(crate) fn delimiter(line: &str) -> Option<Vec<Option<Align>>> {
    let (line, ranges) = cells(line);
    if ranges.is_empty() || !has_pipe(line) {
        return None;
    }
    let mut aligns = Vec::with_capacity(ranges.len());
    for range in ranges {
        let cell = line[range].trim_ascii();
        let left = cell.starts_with(':');
        let right = cell.len() > 1 && cell.ends_with(':');
        let dashes = &cell[usize::from(left)..cell.len() - usize::from(right)];
        if dashes.is_empty() || !dashes.bytes().all(|b| b == b'-') {
            return None;
        }
        aligns.push(match (left, right) {
            (true, true) => Some(Align::Center),
            (true, false) => Some(Align::Left),
            (false, true) => Some(Align::Right),
            (false, false) => None,
        });
    }
    Some(aligns)
}

/// Whether `header` and `next` start a table: a line with an unescaped
/// pipe, then a delimiter row with as many cells.
pub(crate) fn starts_table(header: &str, next: &str) -> bool {
    has_pipe(header) && delimiter(next).is_some_and(|aligns| aligns.len() == cells(header).1.len())
}

/// Whether `rest` starts with a line break tag, `<br>`, `<br/>` or
/// `<br />` in any case; its length.
fn line_break(rest: &str) -> Option<usize> {
    ["<br>", "<br/>", "<br />"].iter().find_map(|tag| {
        rest.get(..tag.len()).filter(|start| start.eq_ignore_ascii_case(tag)).map(|_| tag.len())
    })
}

/// A cell's text from its source: `\|` is a pipe, in code spans too, a
/// line break tag is a line break, and the rest is inline Markdown.
pub(crate) fn cell_text(source: &str) -> InlineText {
    let source = source.trim_ascii();
    let mut text = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(ch) = rest.chars().next() {
        if ch == '\\' {
            let mut chars = rest[1..].chars();
            match chars.next() {
                Some('|') => text.push('|'),
                Some(next) => text.extend([ch, next]),
                None => text.push(ch),
            }
            rest = chars.as_str();
        } else if let Some(len) = line_break(rest) {
            text.push('\n');
            rest = &rest[len..];
        } else {
            text.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }
    let mut out = InlineText::new();
    parse_inline(&text, &Marks::default(), &mut out);
    out
}

/// A pipe table as read: each column's alignment and each row's cells,
/// the header row first. A row holds the cells its line has, at most
/// one per column: the cells after them are empty, and a line with more
/// keeps the excess, pipes included, as text at the end of its last
/// cell.
pub(crate) struct Parsed {
    pub aligns: Vec<Option<Align>>,
    pub rows: Vec<Vec<InlineText>>,
}

impl Parsed {
    /// The cell of `row` in column `column`; `None` when it is empty,
    /// also past the end of its line.
    pub fn cell(&self, row: usize, column: usize) -> Option<&InlineText> {
        self.rows.get(row)?.get(column).filter(|text| !text.is_empty())
    }
}

/// How large a table [`parse`] reads: rows, the header among them, and
/// columns.
pub(crate) type Most = (usize, usize);

/// Reads `lines`: a header, a delimiter row, then the body rows.
/// `None` when they are no table, or one with more rows or columns
/// than `most`, which is known before any cell is read.
pub(crate) fn parse(lines: &[&str], (rows_most, columns_most): Most) -> Option<Parsed> {
    let (header, rest) = lines.split_first()?;
    let (delimiter_row, body) = rest.split_first()?;
    let aligns = delimiter(delimiter_row)?;
    let columns = aligns.len();
    if columns > columns_most || body.len() + 1 > rows_most {
        return None;
    }
    let mut rows = Vec::with_capacity(body.len() + 1);
    for line in std::iter::once(header).chain(body) {
        let (line, ranges) = cells(line);
        let mut row: Vec<InlineText> = Vec::with_capacity(ranges.len().min(columns));
        for (index, range) in ranges.iter().enumerate().take(columns) {
            let end = if index + 1 == columns { ranges[ranges.len() - 1].end } else { range.end };
            row.push(cell_text(&line[range.start..end]));
        }
        rows.push(row);
    }
    Some(Parsed { aligns, rows })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(line: &str) -> Vec<&str> {
        let (line, ranges) = cells(line);
        ranges.into_iter().map(|range| &line[range]).collect()
    }

    #[test]
    fn cells_are_split_at_unescaped_pipes_and_outer_pipes_dropped() {
        assert_eq!(texts("| a | b |"), [" a ", " b "]);
        assert_eq!(texts("a | b"), ["a ", " b"]);
        assert_eq!(texts("|| b |"), ["", " b "]);
        assert_eq!(texts("||"), [""]);
        assert!(texts("|").is_empty());
        assert_eq!(texts(r"| a \| b | c |"), [r" a \| b ", " c "]);
        assert_eq!(texts(r"| a \\| b |"), [r" a \\", " b "]);
        assert_eq!(texts(r"a \|"), [r"a \|"]);
    }

    #[test]
    fn a_delimiter_row_gives_each_column_its_alignment() {
        let aligns = delimiter("| --- | :--- | :---: | ---: |").unwrap();
        assert_eq!(aligns, [None, Some(Align::Left), Some(Align::Center), Some(Align::Right)]);
        assert_eq!(delimiter("-|-"), Some(vec![None, None]));
        for line in ["---", "| |", "| -a- |", "| : |", "| :: |", "|", "| - | x |"] {
            assert_eq!(delimiter(line), None, "{line}");
        }
    }

    #[test]
    fn a_cell_reads_escaped_pipes_and_line_breaks() {
        assert_eq!(cell_text(r" a \| b ").text(), "a | b");
        assert_eq!(cell_text(r"`a \| b`").text(), "a | b");
        assert_eq!(cell_text("a<br>b<BR/>c<br />d").text(), "a\nb\nc\nd");
        assert_eq!(cell_text(r"a\<br>b").text(), "a<br>b");
        assert_eq!(cell_text("é\\").text(), "é\\");
    }

    #[test]
    fn short_and_long_rows_fit_the_header() {
        let lines = ["| a | b |", "| - | - |", "| x |", "| x | y | z |", "x | y \\| z"];
        let parsed = parse(&lines, (usize::MAX, usize::MAX)).unwrap();
        let rows: Vec<Vec<&str>> = (0..parsed.rows.len())
            .map(|row| (0..2).map(|c| parsed.cell(row, c).map_or("", InlineText::text)).collect())
            .collect();
        assert_eq!(rows, [vec!["a", "b"], vec!["x", ""], vec!["x", "y | z"], vec!["x", "y | z"]]);
        assert!(parse(&lines, (3, 2)).is_none(), "four rows");
        assert!(parse(&lines, (4, 1)).is_none(), "two columns");
        assert!(parse(&lines, (4, 2)).is_some());
    }
}
