// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How a button is written where it cannot be pressed: its label. The
//! lossless forms alone keep its action.

use editor_model::{ActionButton, BlockId, Document, InlineText};

/// The label on one line; `None` for a button without one.
fn label(doc: &Document, id: BlockId) -> Option<String> {
    let label = ActionButton::of(doc.block_ref(id)?)?.label;
    let label = label.trim().replace(['\n', '\r', editor_model::ATOM_CHAR], " ");
    (!label.is_empty()).then_some(label)
}

pub(crate) fn plain(doc: &Document, id: BlockId, indent: &str, out: &mut String) {
    if let Some(label) = label(doc, id) {
        out.push_str(&format!("{indent}{label}\n"));
    }
}

pub(crate) fn html(doc: &Document, id: BlockId, out: &mut String) {
    if let Some(label) = label(doc, id) {
        out.push_str("<p data-block-type=\"button\">");
        crate::html::escape_text(&label, out);
        out.push_str("</p>\n");
    }
}

/// For people; not read back as a button.
pub(crate) fn markdown(doc: &Document, id: BlockId, pad: &str, out: &mut String) {
    if let Some(label) = label(doc, id) {
        let text = crate::markdown::inline(&InlineText::plain(&label));
        out.push_str(&format!("{pad}{}\n\n", crate::markdown::paragraph_line(&text)));
    }
}
