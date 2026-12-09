// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use crate::fit::fit;
use editor_model::{ATOM_CHAR, BlockDraft, Document, IdSource, InlineText, Op, Registry, kinds};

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
/// block limit is left out.
pub fn from_plain_text(text: &str, registry: Arc<Registry>, ids: &mut dyn IdSource) -> Document {
    let mut doc = Document::new(registry);
    for line in text.lines() {
        let line: String = line.chars().filter(|ch| *ch != ATOM_CHAR).collect();
        let draft = BlockDraft::new(ids.next_id(), kinds::PARAGRAPH).text(InlineText::plain(&line));
        let draft = fit(draft, doc.limits());
        let index = doc.root().len();
        let _ = doc.apply(&Op::InsertBlock { parent: None, index, block: draft });
    }
    doc
}
