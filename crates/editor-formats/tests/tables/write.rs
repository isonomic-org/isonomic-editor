// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Writing: the form of B40, cells only with text, settings only when
//! set, keys sorted, nothing of removed rows and columns.

use editor_model::*;
use serde_json::json;

use crate::support::*;

#[test]
fn a_table_is_written_as_the_example_of_the_format() {
    let doc = example();
    let expected = json!({
        "id": "000000000000000a0000000000000007",
        "type": "table",
        "props": {
            "$table": {
                "columns": [
                    { "id": "000000000000000a0000000000000008" },
                    { "align": "right", "id": "000000000000000a0000000000000009", "width": 12.5 }
                ],
                "rows": [
                    { "cells": { "000000000000000a0000000000000008": { "text": "Name" },
                                 "000000000000000a0000000000000009": { "text": "Total" } },
                      "id": "000000000000000a000000000000000a" },
                    { "cells": {}, "id": "000000000000000a000000000000000b" }
                ]
            },
            "header_row": true
        },
        "tunes": {},
        "content": null,
        "children": []
    });
    assert_eq!(block_json(&doc, TABLE), expected);
    sound(&doc);
}

#[test]
fn keys_are_sorted_and_rows_and_columns_stay_in_order() {
    let mut doc = example();
    // Moved so that table order is not the order of the IDs.
    doc.apply(&Op::MoveColumn { table: TABLE, column: TOTAL, index: 0 }).unwrap();
    doc.apply(&Op::MoveRow { table: TABLE, row: BODY, index: 0 }).unwrap();
    let text = editor_formats::to_json_string(&doc);
    let at = |needle: &str| text.find(needle).unwrap_or_else(|| panic!("{needle} in {text}"));
    let (name, total) = (hex(NAME.0), hex(TOTAL.0));
    let (head, body) = (hex(HEAD.0), hex(BODY.0));
    assert!(at(&format!("\"id\": \"{total}\"")) < at(&format!("\"id\": \"{name}\"")));
    assert!(at(&format!("\"id\": \"{body}\"")) < at(&format!("\"id\": \"{head}\"")));
    // Inside a row, cells are under their column's ID, in key order.
    assert!(at(&format!("\"{name}\": {{")) < at(&format!("\"{total}\": {{")));
    assert!(at("\"columns\"") < at("\"rows\""));
    sound(&doc);
}

#[test]
fn a_cell_is_written_as_inline_content_and_only_with_text() {
    let mut doc = example();
    let key = CellKey::new(BODY, TOTAL);
    let with = InlineText::plain("12 \u{FFFC}");
    let atom = Atom { kind: "mention".into(), attrs: [("id".into(), "ada".into())].into() };
    let mut with = with;
    with.replace(3..6, &InlineText::atom(atom, Marks::default())).unwrap();
    doc.apply(&Op::ReplaceCellText { table: TABLE, cell: key, range: 0..0, with }).unwrap();
    let bold = Mark::new(MarkKind::Bold, None);
    doc.apply(&Op::AddCellMark { table: TABLE, cell: key, range: 0..2, mark: bold }).unwrap();
    // A cell emptied again is no cell.
    let name = CellKey::new(HEAD, NAME);
    doc.apply(&Op::ReplaceCellText {
        table: TABLE,
        cell: name,
        range: 0..4,
        with: InlineText::new(),
    })
    .unwrap();
    let value = block_json(&doc, TABLE);
    let rows = &value["props"]["$table"]["rows"];
    assert_eq!(rows[0]["cells"], json!({ hex(TOTAL.0): { "text": "Total" } }));
    assert_eq!(
        rows[1]["cells"][hex(TOTAL.0)],
        json!({
            "text": "12 \u{FFFC}",
            "marks": [{ "start": 0, "end": 2, "type": "bold" }],
            "atoms": [{ "at": 3, "kind": "mention", "attrs": { "id": "ada" } }],
        })
    );
    sound(&doc);
}

#[test]
fn settings_are_written_only_when_set() {
    let mut doc = example();
    let clear = ColumnSetting::Width(None);
    doc.apply(&Op::SetColumn { table: TABLE, column: TOTAL, set: clear }).unwrap();
    let center = ColumnSetting::Align(Some(Align::Center));
    doc.apply(&Op::SetColumn { table: TABLE, column: NAME, set: center }).unwrap();
    let left = ColumnSetting::Align(Some(Align::Left));
    doc.apply(&Op::SetColumn { table: TABLE, column: TOTAL, set: left }).unwrap();
    let columns = &block_json(&doc, TABLE)["props"]["$table"]["columns"];
    assert_eq!(
        *columns,
        json!([
            { "align": "center", "id": hex(NAME.0) },
            { "align": "left", "id": hex(TOTAL.0) },
        ])
    );
    sound(&doc);
}

#[test]
fn removed_rows_and_columns_are_not_written() {
    let mut doc = example();
    doc.apply(&Op::RemoveColumn { table: TABLE, column: TOTAL }).unwrap();
    doc.apply(&Op::RemoveRow { table: TABLE, row: BODY }).unwrap();
    let text = editor_formats::to_json_string(&doc);
    assert!(!text.contains(&hex(TOTAL.0)), "{text}");
    assert!(!text.contains(&hex(BODY.0)), "{text}");
    assert!(!text.contains("Total"), "{text}");
    sound(&doc);
}

#[test]
fn an_empty_table_is_written_with_empty_lists() {
    let mut doc = Document::new(tables());
    let block = BlockDraft::new(TABLE, "table");
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
    let value = block_json(&doc, TABLE);
    assert_eq!(value["props"], json!({ "$table": { "columns": [], "rows": [] } }));
    assert_eq!(value["content"], json!(null));
    sound(&doc);
}

#[test]
fn an_atom_attribute_in_a_cell_is_written_at_most_as_deep_as_the_format_takes() {
    let limits = Limits { cell_value_depth: 40, ..Limits::default() };
    let mut doc = Document::with_limits(tables(), limits);
    let deep = |levels: usize| {
        (0..levels).fold(PropValue::Int(1), |inner, _| PropValue::List(vec![inner]))
    };
    let attrs: Props = [("ok".into(), deep(32)), ("deep".into(), deep(33))].into();
    let text = InlineText::atom(Atom { kind: "m".into(), attrs }, Marks::default());
    let draft =
        TableDraft::new(vec![HEAD], vec![Column::new(NAME)]).cell(CellKey::new(HEAD, NAME), text);
    let block = BlockDraft::new(TABLE, "table").table(draft);
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
    let value = block_json(&doc, TABLE);
    let attrs = &value["props"]["$table"]["rows"][0]["cells"][hex(NAME.0)]["atoms"][0]["attrs"];
    assert!(attrs.get("ok").is_some() && attrs.get("deep").is_none(), "{attrs}");
    // The whole property stays inside the 64 levels of a value.
    let raw = serde_json::to_string(&value["props"]["$table"]).unwrap();
    assert!(editor_formats::json_nesting(&raw) <= 64);
}
