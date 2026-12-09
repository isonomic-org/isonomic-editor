// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashSet;
use std::fmt::Write as _;
use std::sync::Arc;

use editor_model::{ATOM_CHAR, BlockId, Changes, Content, Document, SeqIds, Table};
use editor_store::Store;

/// Everything that is wrong with a document, empty when it is valid:
/// the tree is consistent, inline invariants hold, limits hold, the
/// normalization rules hold and the normalization pass is a no-op.
pub fn problems(doc: &Document) -> Vec<String> {
    let mut out = Vec::new();
    let flat = doc.flat();
    if flat.len() != doc.len() {
        out.push(format!("flat has {} blocks, len is {}", flat.len(), doc.len()));
    }
    let mut seen = HashSet::new();
    for id in &flat {
        if !seen.insert(*id) {
            out.push(format!("{id} is listed twice"));
        }
        let Some(block) = doc.get(*id) else {
            out.push(format!("{id} is listed but missing"));
            continue;
        };
        for child in &block.children {
            if doc.parent(*child) != Some(*id) {
                out.push(format!("{child} is under {id} but names another parent"));
            }
        }
        if let Some(parent) = doc.parent(*id)
            && !doc
                .registry()
                .allows_child(&doc.get(parent).map(|b| b.kind.clone()).unwrap(), &block.kind)
            && doc.registry().is_known(&block.kind)
        {
            out.push(format!("{id} breaks its parent's child policy"));
        }
        if doc.depth(*id) > doc.limits().depth {
            out.push(format!("{id} is deeper than the limit"));
        }
        if let Content::Inline(inline) = &block.content {
            let total: usize = inline.runs().iter().map(|run| run.len).sum();
            if total != inline.len() {
                out.push(format!("{id}: runs cover {total} of {} bytes", inline.len()));
            }
            for (range, run) in inline.spans() {
                if run.len == 0 {
                    out.push(format!("{id}: empty run"));
                }
                if run.atom.is_some() && inline.text().get(range.clone()) != Some("\u{FFFC}") {
                    out.push(format!("{id}: atom run {range:?} is not one placeholder"));
                }
            }
            for pair in inline.runs().windows(2) {
                if pair[0].atom.is_none()
                    && pair[1].atom.is_none()
                    && pair[0].marks == pair[1].marks
                {
                    out.push(format!("{id}: adjacent runs with equal marks"));
                }
            }
        }
        if let Content::Plain(text) = &block.content
            && text.contains(ATOM_CHAR)
        {
            out.push(format!("{id}: plain text holds an atom placeholder"));
        }
    }
    out.extend(table_problems(doc));
    for id in doc.root() {
        if doc.parent(*id).is_some() {
            out.push(format!("top-level {id} names a parent"));
        }
    }
    if doc.len() > doc.limits().blocks {
        out.push("more blocks than the limit".into());
    }
    match doc.root().last().and_then(|id| doc.get(*id)) {
        None => out.push("no blocks".into()),
        Some(last) if !last.content.has_text() => out.push("last block has no text".into()),
        _ => {}
    }
    let all = Changes { changed: flat, ..Changes::default() };
    let repairs = editor_commands::normalize(doc, &all, &mut SeqIds::new(u64::MAX));
    if !repairs.is_empty() {
        out.push(format!("normalization is not a no-op: {repairs:?}"));
    }
    out
}

/// Everything that is wrong with the tables of a document, empty when
/// they are valid: see [`one_table`]; and the document's count of
/// filled cells is theirs.
pub fn table_problems(doc: &Document) -> Vec<String> {
    let mut out = Vec::new();
    let mut cells = 0;
    for id in doc.flat() {
        if let Some(table) = doc.get(id).and_then(|block| block.content.table()) {
            cells += table.filled();
            one_table(id, table, &mut out);
        }
    }
    if cells != doc.filled_cells() {
        out.push(format!("{cells} filled cells, the document counts {}", doc.filled_cells()));
    }
    out
}

/// What is wrong with a table: a row or column listed twice, a column
/// setting out of range, a cell held that names no listed row or
/// column, an empty cell held, or runs that do not cover a cell's text.
fn one_table(id: BlockId, table: &Table, out: &mut Vec<String>) {
    let rows: HashSet<_> = table.rows().iter().collect();
    if rows.len() != table.rows().len() {
        out.push(format!("{id}: a row is listed twice"));
    }
    let columns: HashSet<_> = table.columns().iter().map(|column| column.id).collect();
    if columns.len() != table.columns().len() {
        out.push(format!("{id}: a column is listed twice"));
    }
    if table.columns().iter().any(|column| !column.fits()) {
        out.push(format!("{id}: a column setting is out of range"));
    }
    let filled = table.filled_cells();
    if filled.len() != table.filled() {
        out.push(format!("{id}: {} cells held, {} counted", filled.len(), table.filled()));
    }
    for (key, text) in filled {
        if !rows.contains(&key.row) || !columns.contains(&key.column) {
            out.push(format!("{id}: cell {key:?} names no listed row or column"));
        }
        if text.is_empty() {
            out.push(format!("{id}: cell {key:?} is held empty"));
        }
        let total: usize = text.runs().iter().map(|run| run.len).sum();
        if total != text.len() || text.runs().iter().any(|run| run.len == 0) {
            out.push(format!("{id}: the runs of cell {key:?} do not cover its text"));
        }
    }
}

#[track_caller]
pub fn assert_valid(doc: &Document, context: &str) {
    let found = problems(doc);
    assert!(found.is_empty(), "{context}: {found:#?}");
}

/// A text form of the whole document, for comparing replicas and
/// round trips: every block in order with its parent, type,
/// properties, tunes and content.
pub fn fingerprint(doc: &Document) -> String {
    let mut out = String::new();
    for id in doc.flat() {
        let Some(block) = doc.get(id) else { continue };
        let _ = writeln!(
            out,
            "{id} under {:?}: {} {:?} {:?} {:?}",
            doc.parent(id),
            block.kind,
            block.props,
            block.tunes,
            block.content
        );
    }
    out
}

/// The store's document as another replica sees it after opening the
/// store's saved bytes.
pub fn reopened(store: &Store, replica: u64) -> Document {
    let bytes = store.export_snapshot().expect("export");
    let registry = Arc::new(editor_blocks::standard_registry());
    Store::open(registry, replica, &bytes).expect("open").snapshot()
}
