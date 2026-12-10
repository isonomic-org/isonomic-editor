// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fixture replay: a folder of small input files, each with the output
//! it is expected to give, replayed by one test per area.
//!
//! A case is an input file `<name>.<ext>` in `corpus/fixtures/<area>/`
//! and its expected output `<name>.<out>` next to it. Set
//! `UPDATE_GOLDEN=1` to write the outputs of every case anew; read the
//! whole diff before committing it.
//!
//! `known.txt` lists cases that show an open defect: one line each,
//! `<name> #<issue> <what is wrong>`. The expected file of a known case
//! holds the correct output, written by hand; it is never rewritten,
//! and the case fails as stale once the output matches, so the line is
//! removed with the fix.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use editor_blocks::{normalizer, standard_registry};
use editor_model::*;
use editor_store::Store;

/// Fixture files stay as small as source files.
const MAX_BYTES: usize = 20 * 1024;

/// The caret, and the two ends of a text range, in a starting document.
pub const CARET: char = '‸';
pub const ANCHOR: char = '«';
pub const HEAD: char = '»';

fn folder(area: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../corpus/fixtures").join(area)
}

/// Known defects by case name: the issue and what is wrong.
fn known(dir: &Path) -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(dir.join("known.txt")).unwrap_or_default();
    let mut out = BTreeMap::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("//")) {
        let (name, why) = line.split_once(' ').unwrap_or((line, ""));
        assert!(why.trim_start().starts_with('#'), "known.txt: {name} names no issue");
        out.insert(name.to_owned(), why.trim().to_owned());
    }
    out
}

/// Replays every case of `area`. `inputs` are the input extensions,
/// `output` the extension of the expected file, `run` maps an input
/// (its extension and text) to the output.
pub fn replay(area: &str, inputs: &[&str], output: &str, run: impl Fn(&str, &str) -> String) {
    let dir = folder(area);
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    let known = known(&dir);
    let mut names = Vec::new();
    let mut failures = Vec::new();
    let mut entries: Vec<PathBuf> =
        std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    entries.sort();
    for path in &entries {
        let file = path.file_name().unwrap().to_str().unwrap().to_owned();
        let size = std::fs::metadata(path).unwrap().len() as usize;
        assert!(size < MAX_BYTES, "{area}/{file} is over 20 KB; split it");
        let Some((name, ext)) = file.split_once('.') else { continue };
        if ext == output || file == "known.txt" {
            let input = inputs.iter().any(|e| dir.join(format!("{name}.{e}")).exists());
            assert!(input || file == "known.txt", "{area}/{file} has no input");
            continue;
        }
        assert!(inputs.contains(&ext), "{area}/{file}: unknown kind of file");
        names.push(name.to_owned());
        let source = std::fs::read_to_string(path).unwrap();
        let expected_path = dir.join(format!("{name}.{output}"));
        let actual = match catch_unwind(AssertUnwindSafe(|| run(ext, &source))) {
            Ok(actual) => actual,
            Err(_) => {
                failures.push(format!("{name}: panicked"));
                continue;
            }
        };
        let is_known = known.contains_key(name);
        if update && !is_known {
            std::fs::write(&expected_path, &actual).unwrap();
        }
        let Ok(expected) = std::fs::read_to_string(&expected_path) else {
            failures.push(format!("{name}: no {name}.{output}; run with UPDATE_GOLDEN=1"));
            continue;
        };
        match (actual == expected, is_known) {
            (true, false) | (false, true) => {}
            (false, false) => failures.push(format!(
                "{name}: output differs\n--- expected\n{expected}\n--- actual\n{actual}"
            )),
            (true, true) => failures.push(format!(
                "{name}: listed in known.txt ({}) but now matches; remove the line",
                known[name]
            )),
        }
    }
    for name in known.keys() {
        if !names.contains(name) {
            failures.push(format!("known.txt names {name}, which is not a case"));
        }
    }
    assert!(!names.is_empty(), "{area} has no cases");
    assert!(failures.is_empty(), "{area}: {} failing\n\n{}", failures.len(), failures.join("\n\n"));
}

/// Splits a case file into its first part and the named sections that
/// follow it, each opened by a line `==== <name>`.
pub fn sections(source: &str) -> (String, Vec<(String, String)>) {
    let mut parts = source.split("\n==== ");
    let head = parts.next().unwrap_or_default().to_owned();
    let rest = parts
        .map(|part| {
            let (name, body) = part.split_once('\n').unwrap_or((part, ""));
            (name.trim().to_owned(), body.to_owned())
        })
        .collect();
    (head, rest)
}

/// A store over a document read from Markdown, and the selection its
/// markers set; the markers are taken out of the text.
pub fn open(markdown: &str) -> (Store, Option<Selection>) {
    let registry = Arc::new(standard_registry());
    let mut store = Store::new(registry.clone(), 1);
    store.set_normalizer(normalizer());
    let mut doc = editor_formats::from_markdown(markdown, registry, store.ids());
    let mut found: BTreeMap<char, Position> = BTreeMap::new();
    for id in doc.flat() {
        loop {
            let text = doc.get(id).unwrap().content.text().to_owned();
            let Some((at, ch)) =
                text.char_indices().find(|(_, c)| [CARET, ANCHOR, HEAD].contains(c))
            else {
                break;
            };
            found.insert(ch, Position::new(id, at));
            let range = at..at + ch.len_utf8();
            doc.apply(&Op::ReplaceText { id, range, with: InlineText::new() }).unwrap();
        }
    }
    let in_cells = cell_markers(&mut doc);
    let tx = Transaction { ops: doc.insert_ops(), selection: None, intent: Intent::Command };
    store.apply_unrecorded(&tx).unwrap();
    let selection = match (found.get(&CARET), found.get(&ANCHOR), found.get(&HEAD)) {
        (Some(at), ..) => Some(Selection::caret(at.block, at.offset)),
        (None, Some(anchor), Some(head)) => Some(Selection::Text { anchor: *anchor, head: *head }),
        _ => in_cells,
    };
    (store, selection)
}

/// The markers in a table's cells, taken out of their text: the caret,
/// or the anchor and the head, in one cell a range of its text, in two
/// cells the cells between them.
fn cell_markers(doc: &mut Document) -> Option<Selection> {
    let mut found: BTreeMap<char, (BlockId, CellKey, usize)> = BTreeMap::new();
    for id in doc.flat() {
        let Some(table) = doc.get(id).and_then(|block| block.content.table()).cloned() else {
            continue;
        };
        for row in table.rows() {
            for column in table.columns() {
                let cell = CellKey::new(*row, column.id);
                loop {
                    let doc_table = doc.get(id).and_then(|block| block.content.table());
                    let text = doc_table.and_then(|t| t.cell(cell)).map_or("", |t| t.text());
                    let Some((at, ch)) =
                        text.char_indices().find(|(_, c)| [CARET, ANCHOR, HEAD].contains(c))
                    else {
                        break;
                    };
                    found.insert(ch, (id, cell, at));
                    let range = at..at + ch.len_utf8();
                    let with = InlineText::new();
                    doc.apply(&Op::ReplaceCellText { table: id, cell, range, with }).unwrap();
                }
            }
        }
    }
    match (found.get(&CARET), found.get(&ANCHOR), found.get(&HEAD)) {
        (Some((table, cell, at)), ..) => Some(Selection::cell_caret(*table, *cell, *at)),
        (None, Some(a), Some(h)) if a.1 == h.1 => Some(Selection::cell_range(a.0, a.1, a.2, h.2)),
        (None, Some(a), Some(h)) => editor_commands::cells_between(doc, a.0, a.1, h.1),
        _ => None,
    }
}

/// The document as an indented outline: each block with its kind and
/// properties, then its text one run per line with the run's marks,
/// then where the selection is in it, then its children.
pub fn outline(doc: &Document, selection: Option<&Selection>) -> String {
    let mut out = String::new();
    for id in doc.root() {
        block(doc, *id, selection, 0, &mut out);
    }
    if let Some(Selection::Blocks(ids)) = selection {
        let flat = doc.flat();
        let at: Vec<_> = ids.iter().filter_map(|id| flat.iter().position(|f| f == id)).collect();
        out.push_str(&format!("blocks selected {at:?}\n"));
    }
    out
}

fn block(
    doc: &Document,
    id: BlockId,
    selection: Option<&Selection>,
    depth: usize,
    out: &mut String,
) {
    let pad = "  ".repeat(depth);
    let block = doc.get(id).unwrap();
    out.push_str(&format!("{pad}{}", block.kind.as_str()));
    for (key, value) in &block.props {
        out.push_str(&format!(" {key}={}", value_text(value)));
    }
    for (key, value) in &block.tunes {
        out.push_str(&format!(" tune:{key}={}", value_text(value)));
    }
    out.push('\n');
    match &block.content {
        Content::Inline(inline) => {
            for (range, run) in inline.spans() {
                out.push_str(&format!("{pad}  | {}", run_text(&inline.text()[range], run)));
                out.push('\n');
            }
        }
        Content::Plain(text) if !text.is_empty() => {
            out.push_str(&format!("{pad}  | {text:?}\n"));
        }
        Content::Table(table) => {
            table_outline(table, &pad, out);
            cell_selection(table, id, selection, &pad, out);
        }
        _ => {}
    }
    if let Some(Selection::Text { anchor, head }) = selection {
        if anchor == head && anchor.block == id {
            out.push_str(&format!("{pad}  {CARET} {}\n", anchor.offset));
        } else {
            for (mark, at) in [(ANCHOR, anchor), (HEAD, head)] {
                if at.block == id {
                    out.push_str(&format!("{pad}  {mark} {}\n", at.offset));
                }
            }
        }
    }
    for child in &block.children {
        self::block(doc, *child, selection, depth + 1, out);
    }
}

/// A table: its columns (`-` or the alignment, then any width), then
/// each row and, by column number, the runs of its cells with text.
fn table_outline(table: &Table, pad: &str, out: &mut String) {
    let columns: Vec<String> = table
        .columns()
        .iter()
        .map(|column| {
            let align = match column.align {
                Some(Align::Left) => "left",
                Some(Align::Center) => "center",
                Some(Align::Right) => "right",
                _ => "-",
            };
            match column.width {
                Some(width) => format!("{align}@{width}"),
                None => align.to_owned(),
            }
        })
        .collect();
    out.push_str(&format!("{pad}  columns {}\n", columns.join(" ")));
    for (at, row) in table.rows().iter().enumerate() {
        out.push_str(&format!("{pad}  row {at}\n"));
        for (index, column) in table.columns().iter().enumerate() {
            let Some(text) = table.cell(CellKey::new(*row, column.id)) else { continue };
            for (range, run) in text.spans() {
                out.push_str(&format!(
                    "{pad}    {index} | {}\n",
                    run_text(&text.text()[range], run)
                ));
            }
        }
    }
}

/// Where a selection in this table is: the caret or the ends of a range
/// by row and column number and offset, or the rows and columns of
/// selected cells by number, the anchor's first.
fn cell_selection(
    table: &Table,
    id: BlockId,
    selection: Option<&Selection>,
    pad: &str,
    out: &mut String,
) {
    let place = |cell: &CellKey| {
        let row = table.row_index(cell.row).map_or("?".to_owned(), |at| at.to_string());
        let column = table.column_index(cell.column).map_or("?".to_owned(), |at| at.to_string());
        format!("{row}.{column}")
    };
    match selection {
        Some(Selection::CellText { table: at, cell, anchor, head, .. }) if *at == id => {
            let cell = place(cell);
            match anchor == head {
                true => out.push_str(&format!("{pad}  {CARET} cell {cell} {head}\n")),
                false => {
                    out.push_str(&format!("{pad}  {ANCHOR}{HEAD} cell {cell} {anchor}..{head}\n"))
                }
            }
        }
        Some(Selection::Cells { table: at, rows, columns }) if *at == id => {
            let rows: Vec<_> = rows.iter().filter_map(|r| table.row_index(*r)).collect();
            let columns: Vec<_> = columns.iter().filter_map(|c| table.column_index(*c)).collect();
            out.push_str(&format!("{pad}  cells rows {rows:?} columns {columns:?}\n"));
        }
        _ => {}
    }
}

fn run_text(text: &str, run: &Run) -> String {
    let mut out = match &run.atom {
        Some(atom) => {
            let attrs: Vec<_> =
                atom.attrs.iter().map(|(k, v)| format!("{k}={}", value_text(v))).collect();
            format!("@{} {{{}}}", atom.kind, attrs.join(" "))
        }
        None => format!("{text:?}"),
    };
    for mark in run.marks.iter() {
        out.push(' ');
        out.push_str(mark.kind().key());
        if let Some(value) = mark.value() {
            out.push_str(&format!("={value:?}"));
        }
    }
    out
}

fn value_text(value: &PropValue) -> String {
    match value {
        PropValue::Text(text) => format!("{text:?}"),
        PropValue::Int(n) => n.to_string(),
        PropValue::Bool(b) => b.to_string(),
        other => format!("{other:?}"),
    }
}
