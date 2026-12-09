// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The limits of B35 on reading: rows, columns and cells past one are
//! left out, in list order, then document, row and column order, and
//! the rest of the table is kept.

use editor_model::*;
use serde_json::{Value, json};

use crate::support::*;

/// `$table` of `rows` by `columns`, every cell holding `text`.
fn grid(rows: u128, columns: u128, text: &str) -> Value {
    let columns: Vec<Value> = (0..columns).map(|c| json!({ "id": hex(1000 + c) })).collect();
    let rows: Vec<Value> = (0..rows)
        .map(|r| {
            let cells: serde_json::Map<String, Value> = columns
                .iter()
                .map(|c| (c["id"].as_str().unwrap().to_owned(), json!({ "text": text })))
                .collect();
            json!({ "id": hex(r), "cells": cells })
        })
        .collect();
    json!({ "columns": columns, "rows": rows })
}

fn table_block(id: u128, raw: &Value) -> String {
    format!(
        r#"{{"id":"{}","type":"table","props":{{"$table":{raw}}},"tunes":{{}},"content":null,"children":[]}}"#,
        BlockId(id)
    )
}

fn read_limited(raw: &Value, limits: Limits) -> Document {
    let doc = read_in(&table_with(&raw.to_string()), tables(), limits);
    sound(&doc);
    doc
}

#[test]
fn rows_and_columns_past_their_limit_are_left_out_with_their_cells() {
    let limits = Limits { table_rows: 3, table_columns: 2, ..Limits::default() };
    let doc = read_limited(&grid(5, 4, "x"), limits);
    let table = table(&doc, TABLE);
    assert_eq!(table.rows(), [RowId(0), RowId(1), RowId(2)]);
    let columns: Vec<u128> = table.columns().iter().map(|column| column.id.0).collect();
    assert_eq!(columns, [1000, 1001]);
    assert_eq!(table.filled(), 6);
}

#[test]
fn entries_passed_over_do_not_count_toward_a_limit() {
    let mut raw = grid(2, 1, "x");
    let rows = raw["rows"].as_array_mut().unwrap();
    rows.insert(0, json!({ "id": "bad" }));
    rows.insert(1, json!({ "id": hex(1) }));
    let limits = Limits { table_rows: 2, ..Limits::default() };
    let doc = read_limited(&raw, limits);
    assert_eq!(table(&doc, TABLE).rows(), [RowId(1), RowId(0)]);
}

#[test]
fn cells_past_the_table_cell_limit_are_left_out_in_row_then_column_order() {
    let mut raw = grid(3, 3, "x");
    // Columns listed in another order than their IDs.
    raw["columns"].as_array_mut().unwrap().reverse();
    let limits = Limits { table_cells: 4, ..Limits::default() };
    let doc = read_limited(&raw, limits);
    let table = table(&doc, TABLE);
    assert_eq!(table.filled(), 4);
    let kept: Vec<(u128, u128)> =
        table.filled_cells().iter().map(|(key, _)| (key.row.0, key.column.0)).collect();
    assert_eq!(kept, [(0, 1002), (0, 1001), (0, 1000), (1, 1002)]);
    assert_eq!(doc.over_limit(TABLE), None, "what is left is within the limits");
}

#[test]
fn cells_past_the_document_cell_limit_are_left_out_in_document_order() {
    let limits = Limits { document_cells: 5, ..Limits::default() };
    let first = table_block(1, &grid(1, 3, "a"));
    let nested = table_block(3, &grid(2, 2, "c"));
    let parent = format!(
        r#"{{"id":"{}","type":"paragraph","props":{{}},"tunes":{{}},"content":{{"text":"p"}},"children":[{nested}]}}"#,
        BlockId(2)
    );
    let last = table_block(4, &grid(1, 1, "d"));
    let doc = read_in(&wrap(&[first, parent, last].join(",")), tables(), limits);
    assert_eq!(table(&doc, BlockId(1)).filled(), 3);
    assert_eq!(table(&doc, BlockId(3)).filled(), 2);
    assert_eq!(table(&doc, BlockId(4)).filled(), 0);
    assert_eq!(table(&doc, BlockId(4)).rows().len(), 1, "the rest of the table is kept");
    assert_eq!(doc.filled_cells(), 5);
    sound(&doc);
}

#[test]
fn a_cell_past_its_text_or_mark_limit_is_left_out() {
    let limits = Limits { cell_text_bytes: 4, cell_runs: 2, ..Limits::default() };
    let mut raw = grid(1, 3, "1234");
    let cells = raw["rows"][0]["cells"].as_object_mut().unwrap();
    let ids: Vec<String> = cells.keys().cloned().collect();
    cells[&ids[1]] = json!({ "text": "12345" });
    let marks = [{ json!({ "start": 1, "end": 2, "type": "bold" }) }];
    cells[&ids[2]] = json!({ "text": "1234", "marks": marks });
    let doc = read_limited(&raw, limits);
    let table = table(&doc, TABLE);
    assert_eq!(table.filled(), 1);
    assert_eq!(cell_text(table, RowId(0), ColumnId(1000)), "1234");
}

#[test]
fn a_table_larger_than_a_block_holds_in_properties_is_read_when_tables_are_known() {
    let limits = Limits { text_bytes: 256, ..Limits::default() };
    let raw = grid(4, 4, "some words");
    assert!(raw.to_string().len() > 256);
    let text = table_with(&raw.to_string());
    let doc = read_in(&text, tables(), limits.clone());
    assert_eq!(table(&doc, TABLE).filled(), 16);
    // A reader that knows no tables leaves such a block out, as any
    // block past a limit.
    let kept = read_in(&text, plain(), limits);
    assert!(kept.get(TABLE).is_none());
}

#[test]
fn a_table_reads_whatever_the_limit_on_value_nesting() {
    let limits = Limits { depth: 1, value_depth: 0, ..Limits::default() };
    let deep = (0..32).fold(json!(1), |inner, _| json!([inner]));
    let col = hex(1);
    let raw = json!({
        "columns": [{ "id": col }],
        "rows": [{ "id": hex(2), "cells": { col.clone(): {
            "text": "\u{FFFC}",
            "atoms": [{ "at": 0, "kind": "m", "attrs": { "v": deep } }],
        } } }],
    });
    let doc = read_in(&table_with(&raw.to_string()), tables(), limits);
    assert_eq!(table(&doc, TABLE).filled(), 1);
}
