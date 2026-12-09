// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The allow-list keeps a table's markup exactly as the table writer
//! makes it, and nothing more.

use editor_formats::{sanitize_html, to_html};
use editor_model::*;

use crate::support::*;

#[test]
fn the_allow_list_keeps_what_the_table_writer_writes() {
    let mut columns = columns(2);
    columns[0] = columns[0].width(12.5).align(Align::Center);
    columns[1] = columns[1].width(2.0).align(Align::Right);
    let props = [("header_column", PropValue::Bool(true))];
    let doc = grid_doc(&[&["a", "b"], &["c", "d"]], columns, &props);
    let html = to_html(&doc);
    assert!(html.contains("<col style=\"width: 12.5rem\"><col style=\"width: 2rem\">"), "{html}");
    assert!(html.contains("<th scope=\"row\" style=\"text-align: center\">c</th>"), "{html}");
    let flat = html.replace('\n', "");
    assert_eq!(sanitize_html(&html).replace('\n', ""), flat);
}

#[test]
fn the_allow_list_drops_other_attributes_and_styles() {
    for (markup, kept) in [
        (r#"<th scope="colgroup">x</th>"#, "<th>x</th>"),
        (r#"<th scope="row" onclick="x()">x</th>"#, r#"<th scope="row">x</th>"#),
        (r#"<td scope="row">x</td>"#, "<td>x</td>"),
        (r#"<td style="text-align: justify">x</td>"#, "<td>x</td>"),
        (r#"<td style="text-align: left; color: red">x</td>"#, "<td>x</td>"),
        (r#"<td style="color: red">x</td>"#, "<td>x</td>"),
        (r#"<col style="width: 100px">"#, "<col>"),
        (r#"<col style="width: 61rem">"#, "<col>"),
        (r#"<col style="width: 1e1rem">"#, "<col>"),
        (r#"<col style="width: 12.rem">"#, "<col>"),
        (r#"<col style="width: 012rem">"#, "<col>"),
        (r#"<col style="width: 12.0rem">"#, "<col>"),
        (r#"<col style="width: 12.5rem">"#, r#"<col style="width: 12.5rem">"#),
        (r#"<col style="width: 10rem" span="2">"#, r#"<col style="width: 10rem">"#),
        (r#"<p style="text-align: left">x</p>"#, "<p>x</p>"),
        (r#"<colgroup><col></colgroup>"#, "<colgroup><col></colgroup>"),
        (
            r#"<th scope='col' style='text-align: right'>x</th>"#,
            r#"<th scope="col" style="text-align: right">x</th>"#,
        ),
    ] {
        assert_eq!(sanitize_html(markup), kept, "{markup}");
    }
}
