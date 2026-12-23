// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use crate::FormatError;
use crate::fit::{Imported, fit};
use editor_model::{
    ATOM_CHAR, BlockDraft, CellKey, Document, IdSource, InlineText, Limits, Op, Registry, Table,
    kinds,
};

/// The document's text, one block per line, children indented.
pub fn to_plain_text(doc: &Document) -> String {
    to_plain_text_with(doc, &crate::FormSet::default())
}

/// Plain text for the document: each block's text, or its type's form
/// in `forms` where it has one, one line per line, indented by depth.
pub fn to_plain_text_with(doc: &Document, forms: &crate::FormSet) -> String {
    // Synced blocks read as what they show.
    let doc = &*crate::expand_synced(doc, &|_| None);
    let mut out = String::new();
    for id in doc.flat() {
        let Some(block) = doc.get(id) else { continue };
        let indent = "  ".repeat(level(doc, id));
        if let Some(form) = forms.give(doc, id, crate::forms::Form::Plain) {
            for line in form.lines() {
                out.push_str(&indent);
                out.push_str(line);
                out.push('\n');
            }
            continue;
        }
        if block.kind.is(kinds::BUTTON) {
            crate::button::plain(doc, id, &indent, &mut out);
            continue;
        }
        if block.kind.is(kinds::EMBED) {
            crate::embed::plain(doc, id, &indent, &mut out);
            continue;
        }
        if let Some(table) = block.content.table() {
            table_text(table, &indent, &mut out);
            continue;
        }
        if !block.content.has_text() {
            continue;
        }
        out.push_str(&indent);
        crate::dates::plain_inline(&block.content.to_inline(), &mut out, |ch| ch);
        out.push('\n');
    }
    out
}

/// How deep a block is written: its depth, less the column lists and
/// columns around it, which add no indent.
fn level(doc: &Document, id: editor_model::BlockId) -> usize {
    let mut level = doc.depth(id).saturating_sub(1);
    let mut at = doc.parent(id);
    while let Some(parent) = at {
        let kind = doc.get(parent).map(|block| block.kind.as_str());
        if matches!(kind, Some(editor_model::kinds::COLUMN_LIST | editor_model::kinds::COLUMN)) {
            level = level.saturating_sub(1);
        }
        at = doc.parent(parent);
    }
    level
}

/// A table, one line per row, cells joined by tabs; a tab or line
/// break inside a cell is written as a space. A table with no column
/// writes nothing.
fn table_text(table: &Table, indent: &str, out: &mut String) {
    if table.columns().is_empty() {
        return;
    }
    for row in table.rows() {
        out.push_str(indent);
        for (index, column) in table.columns().iter().enumerate() {
            if index > 0 {
                out.push('\t');
            }
            if let Some(text) = table.cell(CellKey::new(*row, column.id)) {
                let flat = |ch| if matches!(ch, '\t' | '\n') { ' ' } else { ch };
                crate::dates::plain_inline(text, out, flat);
            }
        }
        out.push('\n');
    }
}

/// Reads text as it is, with no Markdown: each line becomes a
/// paragraph, and nothing in it becomes a mark or a block type. Inline
/// atom placeholders are dropped, since plain text carries no atom.
/// A line longer than the text limit is cut to it; a line past the
/// block limit is left out. Held to the default limits, with no size
/// check; [`from_plain_text_with_limits`] takes the caller's.
pub fn from_plain_text(text: &str, registry: Arc<Registry>, ids: &mut dyn IdSource) -> Document {
    read(text, registry, ids, Limits::default()).doc
}

/// Reads text as [`from_plain_text`] does, held to `limits`: input
/// longer than `limits.paste_bytes` is refused, and the result names
/// the lines that were cut to the text limit.
pub fn from_plain_text_with_limits(
    text: &str,
    registry: Arc<Registry>,
    ids: &mut dyn IdSource,
    limits: Limits,
) -> Result<Imported, FormatError> {
    if text.len() > limits.paste_bytes {
        return Err(FormatError::TooLarge);
    }
    Ok(read(text, registry, ids, limits))
}

fn read(text: &str, registry: Arc<Registry>, ids: &mut dyn IdSource, limits: Limits) -> Imported {
    let mut doc = Document::with_limits(registry, limits);
    let mut cut = Vec::new();
    for line in text.lines() {
        let line: String = line.chars().filter(|ch| *ch != ATOM_CHAR).collect();
        let draft = BlockDraft::new(ids.next_id(), kinds::PARAGRAPH).text(InlineText::plain(&line));
        let (draft, shortened) = fit(draft, doc.limits());
        let (id, index) = (draft.id, doc.root().len());
        if doc.apply(&Op::InsertBlock { parent: None, index, block: draft }).is_ok() && shortened {
            cut.push(id);
        }
    }
    Imported { doc, cut }
}
