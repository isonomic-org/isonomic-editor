// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Damaged `$table` values: whatever is inside, the document reads,
//! the entries that can be read are kept, the rest is passed over, and
//! what comes back is a document the writer reads again.

use editor_model::*;
use serde_json::{Value, json};

use crate::support::*;

fn read_table(raw: &str) -> Document {
    let doc = try_read(&table_with(raw)).unwrap_or_else(|error| panic!("{raw}: {error}"));
    assert!(!doc.get(TABLE).unwrap().props.contains_key(TABLE_KEY), "{raw}");
    sound(&doc);
    doc
}

fn rows_of(doc: &Document) -> Vec<u128> {
    table(doc, TABLE).rows().iter().map(|row| row.0).collect()
}

fn columns_of(doc: &Document) -> Vec<u128> {
    table(doc, TABLE).columns().iter().map(|column| column.id.0).collect()
}

#[test]
fn a_table_value_of_the_wrong_type_is_an_empty_table() {
    for raw in ["null", "true", "1", "1.5", r#""rows""#, "[]", "[{}]", "{}", r#"{"rows":{}}"#] {
        let doc = read_table(raw);
        assert!(rows_of(&doc).is_empty() && columns_of(&doc).is_empty(), "{raw}");
    }
}

#[test]
fn an_id_not_in_its_written_form_is_passed_over() {
    let good = hex(5);
    let bad = [
        json!(null),
        json!(5),
        json!("5"),
        json!(&good[1..]),
        json!(format!("{good}0")),
        json!(format!("{}g", &good[1..])),
        json!(format!(" {}", &good[1..])),
        json!(format!("-{}", &good[1..])),
        json!(format!("+{}", &good[1..])),
        json!("\u{e9}".repeat(16)),
        json!([good.clone()]),
    ];
    let mut entries: Vec<Value> = bad.iter().map(|id| json!({ "id": id })).collect();
    entries.extend([json!(7), json!("x"), json!(null), json!([]), json!({})]);
    entries.push(json!({ "id": good }));
    let raw = json!({ "rows": entries, "columns": entries }).to_string();
    let doc = read_table(&raw);
    assert_eq!(rows_of(&doc), [5]);
    assert_eq!(columns_of(&doc), [5]);
}

#[test]
fn an_id_listed_again_counts_at_its_first_place_with_its_cells() {
    let (a, b, c) = (hex(1), hex(2), hex(3));
    let raw = json!({
        "columns": [{ "id": a }, { "id": b, "width": 10 }, { "id": a.to_uppercase(), "width": 20 }],
        "rows": [
            { "id": c, "cells": { a.clone(): { "text": "first" } } },
            { "id": b, "cells": {} },
            { "id": c.to_uppercase(), "cells": { a.clone(): { "text": "again" }, b.clone(): { "text": "more" } } },
        ],
    })
    .to_string();
    let doc = read_table(&raw);
    assert_eq!(rows_of(&doc), [3, 2]);
    assert_eq!(columns_of(&doc), [1, 2]);
    let table = table(&doc, TABLE);
    assert_eq!(table.columns()[0].width, None);
    assert_eq!(cell_text(table, RowId(3), ColumnId(1)), "first");
    assert_eq!(cell_text(table, RowId(3), ColumnId(2)), "");
    assert_eq!(table.filled(), 1);
}

#[test]
fn two_spellings_of_one_column_in_a_row_name_one_cell() {
    let a = format!("{}a", &hex(0)[1..]);
    let raw = json!({
        "columns": [{ "id": a }],
        "rows": [{ "id": hex(1), "cells": { a.to_uppercase(): { "text": "upper" }, a.clone(): { "text": "lower" } } }],
    })
    .to_string();
    let doc = read_table(&raw);
    assert_eq!(
        cell_text(table(&doc, TABLE), RowId(1), ColumnId(0xa)),
        "upper",
        "first in key order"
    );
}

#[test]
fn a_setting_that_does_not_fit_reads_as_absent() {
    let widths = [json!(1.99), json!(60.01), json!(-5), json!("12"), json!(null), json!([12])];
    let aligns = [json!("justify"), json!("Left"), json!(1), json!(null), json!({})];
    let mut columns = Vec::new();
    for (n, width) in widths.iter().enumerate() {
        columns.push(json!({ "id": hex(n as u128), "width": width }));
    }
    for (n, align) in aligns.iter().enumerate() {
        columns.push(json!({ "id": hex(100 + n as u128), "align": align }));
    }
    columns.push(json!({ "id": hex(200), "width": 2, "align": "center" }));
    columns.push(json!({ "id": hex(201), "width": 60.0, "align": "left" }));
    let doc = read_table(&json!({ "columns": columns, "rows": [] }).to_string());
    let table = table(&doc, TABLE);
    assert_eq!(table.columns().len(), widths.len() + aligns.len() + 2);
    let set: Vec<_> =
        table.columns().iter().filter(|c| c.width.is_some() || c.align.is_some()).collect();
    assert_eq!(set.len(), 2);
    assert_eq!((set[0].width, set[0].align), (Some(2.0), Some(Align::Center)));
    assert_eq!((set[1].width, set[1].align), (Some(60.0), Some(Align::Left)));
}

#[test]
fn a_cell_that_cannot_be_read_is_passed_over() {
    let (col, row) = (hex(1), hex(2));
    let cells = json!({
        hex(9): { "text": "no such column" },
        "not an id": { "text": "x" },
        col.clone(): { "text": "kept", "marks": [7, { "start": 9, "end": 1, "type": "bold" }, { "type": "nope" }], "atoms": "x" },
    });
    let mut rows = vec![json!({ "id": row, "cells": cells })];
    for (n, cells) in [json!(null), json!([]), json!("x"), json!(3)].into_iter().enumerate() {
        rows.push(json!({ "id": hex(10 + n as u128), "cells": cells }));
    }
    for (n, cell) in [
        json!(null),
        json!(1),
        json!("text"),
        json!([]),
        json!({ "text": 5 }),
        json!({ "text": "" }),
    ]
    .into_iter()
    .enumerate()
    {
        rows.push(json!({ "id": hex(20 + n as u128), "cells": { col.clone(): cell } }));
    }
    rows.push(json!({ "id": hex(30) }));
    let doc = read_table(&json!({ "columns": [{ "id": col }], "rows": rows }).to_string());
    let table = table(&doc, TABLE);
    assert_eq!(table.rows().len(), 12, "every row with a readable ID is kept");
    assert_eq!(table.filled(), 1);
    assert_eq!(cell_text(table, RowId(2), ColumnId(1)), "kept");
}

#[test]
fn deep_values_inside_the_table_read_without_error() {
    let deep = |levels: usize| "[".repeat(levels) + &"]".repeat(levels);
    let col = hex(1);
    for junk in [deep(20), deep(60), format!("{}1{}", "{\"a\":".repeat(40), "}".repeat(40))] {
        let raw = format!(
            r#"{{"columns":[{{"id":"{col}","width":{junk}}},{junk}],"rows":[{{"id":"{}","cells":{{"{col}":{junk}}},"x":{junk}}}],"y":{junk}}}"#,
            hex(2)
        );
        let doc = read_table(&raw);
        assert_eq!((rows_of(&doc).len(), columns_of(&doc).len()), (1, 1));
    }
}

#[test]
fn an_atom_attribute_nested_too_deep_in_a_cell_is_left_out_alone() {
    let deep = |levels: usize| "[".repeat(levels) + "1" + &"]".repeat(levels);
    let col = hex(1);
    let raw = format!(
        r#"{{"columns":[{{"id":"{col}"}}],"rows":[{{"id":"{}","cells":{{"{col}":{{"text":"a￼","atoms":[{{"at":1,"kind":"m","attrs":{{"ok":{},"deep":{}}}}}]}}}}}}]}}"#,
        hex(2),
        deep(32),
        deep(33)
    );
    let doc = read_table(&raw);
    let table = table(&doc, TABLE);
    let cell = table.cell(CellKey::new(RowId(2), ColumnId(1))).expect("the cell is kept");
    assert_eq!(cell.text(), "a\u{FFFC}");
    let atom = cell.runs().iter().find_map(|run| run.atom.as_ref()).expect("the atom stays");
    assert!(atom.attrs.contains_key("ok") && !atom.attrs.contains_key("deep"));
}

/// A fixed-seed generator, so the test is the same on every run.
struct Seeded(u64);

impl Seeded {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

fn junk(rng: &mut Seeded) -> Value {
    match rng.below(10) {
        0 => json!(null),
        1 => json!(rng.below(2) == 0),
        2 => json!(rng.below(100) as f64 / 3.0),
        3 => json!(hex(rng.below(4) as u128)),
        4 => json!(["left", "center", "right", "up", ""][rng.below(5)]),
        5 => json!([]),
        6 => json!({}),
        7 => {
            json!({ "text": "\u{e9}\u{FFFC}x", "marks": [{ "start": 0, "end": rng.below(8), "type": "bold" }] })
        }
        8 => json!([{ "id": hex(rng.below(4) as u128) }]),
        _ => json!("\u{1F600}"),
    }
}

/// Replaces one value somewhere in `value` with junk, or adds a key.
fn damage(value: &mut Value, rng: &mut Seeded) {
    let deeper = rng.below(3) > 0;
    match value {
        Value::Array(items) if deeper && !items.is_empty() => {
            let n = rng.below(items.len());
            damage(&mut items[n], rng);
        }
        Value::Object(map) if deeper && !map.is_empty() => {
            let n = rng.below(map.len());
            if let Some(inner) = map.values_mut().nth(n) {
                damage(inner, rng);
            }
        }
        Value::Object(map) if rng.below(4) == 0 => {
            let keys = ["id", "cells", "width", "align", "text", "rows", "columns"];
            let key = if rng.below(8) == 0 { hex(1) } else { keys[rng.below(keys.len())].into() };
            map.insert(key, junk(rng));
        }
        other => *other = junk(rng),
    }
}

#[test]
fn randomly_damaged_tables_read_without_error() {
    let mut rng = Seeded(0x7ab1_e5ee_d000_0001);
    let start = editor_formats::block_to_json(&example(), example().get(TABLE).unwrap());
    let start = start["props"]["$table"].clone();
    for case in 0..1500 {
        let mut raw = start.clone();
        for _ in 0..1 + rng.below(6) {
            damage(&mut raw, &mut rng);
        }
        let raw = raw.to_string();
        let doc = try_read(&table_with(&raw))
            .unwrap_or_else(|error| panic!("case {case}: {raw}: {error}"));
        sound(&doc);
        let table = table(&doc, TABLE);
        assert!(
            table.filled_cells().iter().all(|(key, text)| table.has_cell(*key) && !text.is_empty())
        );
    }
}
