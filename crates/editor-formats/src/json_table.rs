// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A table in canonical JSON (B40): its rows, columns and cells as the
//! reserved property `$table` of a `table` block whose `content` is
//! null. Writing is deterministic; reading is total, so nothing inside
//! `$table` makes a document unreadable.

use std::collections::{HashMap, HashSet};

use editor_model::{
    Align, CellKey, Column, ColumnId, InlineText, Limits, RowId, Table, TableDraft, width_fits,
};
use serde_json::{Map, Value};

use crate::json_inline::inline_within;

/// How deep an atom attribute inside a cell is written at most (B35).
/// With the 8 levels of `$table` around it, the property stays inside
/// the 64 levels every reader of the format takes for a value.
pub(crate) const MOST_CELL_VALUE_LEVELS: usize = 32;

/// The levels of JSON inside a block around an atom attribute in a
/// cell: `props`, `$table`, its list of rows, a row, its cells, a cell,
/// its list of atoms, an atom and its attributes.
pub(crate) const AROUND_CELL_VALUES: usize = 9;

fn id_text(id: u128) -> String {
    format!("{id:032x}")
}

/// An ID in its written form: exactly 32 hex digits.
fn id_of(value: &Value) -> Option<u128> {
    hex_id(value.as_str()?)
}

fn hex_id(text: &str) -> Option<u128> {
    if text.len() != 32 || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    u128::from_str_radix(text, 16).ok()
}

fn align_name(align: Align) -> &'static str {
    match align {
        Align::Center => "center",
        Align::Right => "right",
        _ => "left",
    }
}

fn align_of(value: &Value) -> Option<Align> {
    match value.as_str()? {
        "left" => Some(Align::Left),
        "center" => Some(Align::Center),
        "right" => Some(Align::Right),
        _ => None,
    }
}

/// The `$table` value of a table: rows and columns in order, a cell
/// only when its text is not empty, settings only when set.
pub(crate) fn table_json(table: &Table, cell_json: impl Fn(&InlineText) -> Value) -> Value {
    let columns: Vec<Value> = table
        .columns()
        .iter()
        .map(|column| {
            let mut out = Map::new();
            out.insert("id".into(), Value::from(id_text(column.id.0)));
            if let Some(width) = column.width.filter(|width| width.is_finite()) {
                out.insert("width".into(), Value::from(width));
            }
            if let Some(align) = column.align {
                out.insert("align".into(), Value::from(align_name(align)));
            }
            Value::Object(out)
        })
        .collect();
    let mut cells: HashMap<RowId, Map<String, Value>> = HashMap::new();
    // Only cells of listed rows and columns are written: those of a
    // removed row or column are left out.
    let listed: HashSet<ColumnId> = table.columns().iter().map(|column| column.id).collect();
    for (key, text) in table.filled_cells() {
        if text.is_empty() || !listed.contains(&key.column) {
            continue;
        }
        cells.entry(key.row).or_default().insert(id_text(key.column.0), cell_json(text));
    }
    let rows: Vec<Value> = table
        .rows()
        .iter()
        .map(|row| {
            let mut out = Map::new();
            out.insert("id".into(), Value::from(id_text(row.0)));
            out.insert("cells".into(), Value::Object(cells.remove(row).unwrap_or_default()));
            Value::Object(out)
        })
        .collect();
    let mut out = Map::new();
    out.insert("columns".into(), Value::Array(columns));
    out.insert("rows".into(), Value::Array(rows));
    Value::Object(out)
}

/// The table a `$table` value holds, by the read rules of B36 and
/// within the limits of B35; `room` is how many more filled cells the
/// document takes. An entry that cannot be read is passed over: an ID
/// not in its written form, one listed again, a setting that does not
/// fit, a cell of no listed column. Rows past the row limit and
/// columns past the column limit are left out with their cells; cells
/// past a cell's limits, or past the table's or the document's cell
/// limit counted in row then column order, are left out. An atom
/// attribute nested too deep is left out alone.
pub(crate) fn table_from(value: Option<&Value>, limits: &Limits, room: usize) -> TableDraft {
    let mut draft = TableDraft::default();
    let Some(value) = value.and_then(Value::as_object) else { return draft };
    let entries = |key: &str| value.get(key).and_then(Value::as_array).into_iter().flatten();
    let mut seen = HashSet::new();
    for entry in entries("columns") {
        if draft.columns.len() >= limits.table_columns {
            break;
        }
        let Some(id) = entry.get("id").and_then(id_of) else { continue };
        if !seen.insert(id) {
            continue;
        }
        let mut column = Column::new(ColumnId(id));
        let width = entry.get("width").and_then(Value::as_f64);
        column.width = width.filter(|width| width_fits(*width));
        column.align = entry.get("align").and_then(align_of);
        draft.columns.push(column);
    }
    let at: HashMap<u128, usize> =
        draft.columns.iter().enumerate().map(|(at, column)| (column.id.0, at)).collect();
    let most = limits.table_cells.min(room);
    let depth = limits.cell_value_depth.min(MOST_CELL_VALUE_LEVELS);
    let fits = |text: &InlineText| {
        !text.is_empty()
            && text.len() <= limits.cell_text_bytes
            && text.runs().len() <= limits.cell_runs
    };
    let mut seen = HashSet::new();
    for entry in entries("rows") {
        if draft.rows.len() >= limits.table_rows {
            break;
        }
        let Some(id) = entry.get("id").and_then(id_of) else { continue };
        if !seen.insert(id) {
            continue;
        }
        let row = RowId(id);
        draft.rows.push(row);
        let mut cells: Vec<(usize, &str, ColumnId, InlineText)> = Vec::new();
        for (key, cell) in entry.get("cells").and_then(Value::as_object).into_iter().flatten() {
            let Some(&index) = hex_id(key).and_then(|id| at.get(&id)) else {
                continue;
            };
            let text = inline_within(cell, depth);
            if fits(&text) {
                cells.push((index, key.as_str(), draft.columns[index].id, text));
            }
        }
        // Two spellings of one column ID name one cell: the first in
        // key order counts, whatever order the JSON map iterates in.
        cells.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
        cells.dedup_by_key(|(index, _, _, _)| *index);
        for (_, _, column, text) in cells {
            if draft.cells.len() >= most {
                break;
            }
            draft.cells.push((CellKey::new(row, column), text));
        }
    }
    draft
}
