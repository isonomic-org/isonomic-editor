// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A table as HTML (B40): a `colgroup` with each column's width, the
//! header row in a `thead`, the other rows in a `tbody`, alignment as a
//! style on each cell. The styles are formatted here and nowhere else,
//! so the allow-list knows them exactly.

use editor_model::{Align, Block, CellKey, PropValue, Table, width_fits};

use crate::html::inline;

/// The value of a cell's `text-align` style.
pub(crate) fn align_name(align: Align) -> &'static str {
    match align {
        Align::Center => "center",
        Align::Right => "right",
        _ => "left",
    }
}

/// A column's `width` style: its width in `rem`.
pub(crate) fn width_style(width: f64) -> String {
    format!("width: {width}rem")
}

fn flag(block: &Block, key: &str, default: bool) -> bool {
    block.props.get(key).and_then(PropValue::as_bool).unwrap_or(default)
}

/// Writes a table with at least one row and one column; an empty table
/// writes nothing.
pub(crate) fn table_html(block: &Block, table: &Table, out: &mut String) {
    if table.rows().is_empty() || table.columns().is_empty() {
        return;
    }
    let header_row = flag(block, "header_row", true);
    let header_column = flag(block, "header_column", false);
    out.push_str("<table>\n<colgroup>");
    for column in table.columns() {
        match column.width.filter(|width| width_fits(*width)) {
            Some(width) => out.push_str(&format!("<col style=\"{}\">", width_style(width))),
            None => out.push_str("<col>"),
        }
    }
    out.push_str("</colgroup>\n");
    let row = |at: usize, out: &mut String| {
        let id = table.rows()[at];
        out.push_str("<tr>");
        for (index, column) in table.columns().iter().enumerate() {
            let (tag, scope) = if header_row && at == 0 {
                ("th", " scope=\"col\"")
            } else if header_column && index == 0 {
                ("th", " scope=\"row\"")
            } else {
                ("td", "")
            };
            out.push_str(&format!("<{tag}{scope}"));
            if let Some(align) = column.align {
                out.push_str(&format!(" style=\"text-align: {}\"", align_name(align)));
            }
            out.push('>');
            if let Some(text) = table.cell(CellKey::new(id, column.id)) {
                inline(text, out);
            }
            out.push_str(&format!("</{tag}>"));
        }
        out.push_str("</tr>\n");
    };
    let body = usize::from(header_row);
    if header_row {
        out.push_str("<thead>\n");
        row(0, out);
        out.push_str("</thead>\n");
    }
    if table.rows().len() > body {
        out.push_str("<tbody>\n");
        for at in body..table.rows().len() {
            row(at, out);
        }
        out.push_str("</tbody>\n");
    }
    out.push_str("</table>\n");
}
