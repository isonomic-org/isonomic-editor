// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Columns in HTML: a list is a row of boxes, each column a box as wide
//! as its share.

use editor_model::{Block, Document, PropValue, kinds};

/// Opens the element of a column list or a column; the caller writes
/// its blocks and closes it.
pub(crate) fn columns(doc: &Document, block: &Block, out: &mut String) {
    if block.kind.is(kinds::COLUMN_LIST) {
        out.push_str("<div data-block-type=\"column_list\" style=\"display:flex;gap:1em\">\n");
        return;
    }
    let width = |block: &Block| match block.props.get("width") {
        Some(PropValue::Float(width)) if width.is_finite() && *width > 0.0 => (*width).min(1.0),
        _ => 0.0,
    };
    let siblings: Vec<&Block> =
        doc.children(doc.parent(block.id)).iter().filter_map(|id| doc.get(*id)).collect();
    let even = 1.0 / siblings.len().max(1) as f64;
    let share = |block: &Block| match width(block) {
        0.0 => even,
        width => width,
    };
    let total: f64 = siblings.iter().map(|sibling| share(sibling)).sum();
    let mine = share(block) / if total > 0.0 { total } else { 1.0 };
    let percent = (mine * 1000.0).round() / 10.0;
    out.push_str(&format!(
        "<div data-block-type=\"column\" style=\"flex:0 0 {percent}%;min-width:0\">\n"
    ));
}
