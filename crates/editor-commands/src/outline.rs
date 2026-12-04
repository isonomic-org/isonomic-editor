// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The document's outline: what a table of contents lists.

use editor_model::{BlockId, Document, PropValue, kinds};

/// One entry of the outline: a heading, or a toggle heading, with its
/// level from 1 to 3 and its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutlineEntry {
    pub block: BlockId,
    pub level: u8,
    pub text: String,
}

/// Every heading and toggle heading with text, in document order.
/// Headings inside a collapsed toggle are listed too: the outline is
/// the document's, not the view's.
pub fn outline(doc: &Document) -> Vec<OutlineEntry> {
    doc.flat()
        .into_iter()
        .filter_map(|id| {
            let block = doc.get(id)?;
            let level = block.props.get("level").and_then(PropValue::as_int);
            let level = match block.kind.as_str() {
                kinds::HEADING => level.unwrap_or(1),
                kinds::TOGGLE => level.filter(|level| *level > 0)?,
                _ => return None,
            };
            let text = block.content.text().trim();
            (!text.is_empty()).then(|| OutlineEntry {
                block: id,
                level: level.clamp(1, 3) as u8,
                text: text.to_owned(),
            })
        })
        .collect()
}
