// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use crate::FormatError;
use crate::fit::{Imported, fit};
use editor_model::{
    ATOM_CHAR, BlockDraft, Document, IdSource, InlineText, Limits, Op, Registry, kinds,
};

/// The document's text, one block per line, children indented.
pub fn to_plain_text(doc: &Document) -> String {
    let mut out = String::new();
    for id in doc.flat() {
        let Some(block) = doc.get(id) else { continue };
        if !block.content.has_text() {
            continue;
        }
        for _ in 1..doc.depth(id) {
            out.push_str("  ");
        }
        out.extend(block.content.text().chars().filter(|ch| *ch != ATOM_CHAR));
        out.push('\n');
    }
    out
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
