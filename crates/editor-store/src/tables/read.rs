// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading a table from the replica, whole or only what a change
//! named, by the read rules of B36. Nothing here writes.

use std::collections::HashSet;

use editor_model::{CellKey, CellRead, Column, ColumnId, RowId, Table, TableRead, width_fits};
use loro::{LoroMap, LoroMovableList, LoroValue, ValueOrContainer};

use super::{
    Slot, align_of, cell_key, cells_of, columns_of, decode, parse_cell_key, rows_of, setting_key,
    slot,
};
use crate::read::text_of;

/// The IDs a list holds, in order; an entry that is not an ID is passed
/// over (the model leaves out an ID listed again).
fn ids(list: Option<LoroMovableList>) -> Vec<u128> {
    let Some(LoroValue::List(items)) = list.map(|list| list.get_value()) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| match item {
            LoroValue::String(text) => decode(text),
            _ => None,
        })
        .collect()
}

pub fn rows(meta: &LoroMap) -> Vec<RowId> {
    ids(rows_of(meta)).into_iter().map(RowId).collect()
}

/// The columns with their settings; a setting that does not fit reads
/// as absent.
pub fn columns(meta: &LoroMap) -> Vec<Column> {
    let value = |key: String| match meta.get(&key) {
        Some(ValueOrContainer::Value(value)) => Some(value),
        _ => None,
    };
    ids(columns_of(meta))
        .into_iter()
        .map(|id| {
            let id = ColumnId(id);
            let width = match value(setting_key(id, "width")) {
                Some(LoroValue::Double(width)) => Some(width),
                Some(LoroValue::I64(width)) => Some(width as f64),
                _ => None,
            };
            let align = match value(setting_key(id, "align")) {
                Some(LoroValue::String(name)) => align_of(&name),
                _ => None,
            };
            let mut column = Column::new(id);
            column.width = width.filter(|width| width_fits(*width));
            column.align = align;
            column
        })
        .collect()
}

/// What one cell key holds, as the model reads it.
fn cell(cells: &LoroMap, key: &str) -> Option<CellRead> {
    match slot(cells, key) {
        Slot::Empty => None,
        Slot::Text(text) => Some(CellRead::Text(text_of(&text))),
        Slot::Other => Some(CellRead::Held),
    }
}

/// The whole table. A block without the three objects reads as an
/// empty table.
pub fn whole(meta: &LoroMap) -> TableRead {
    let mut read = TableRead {
        rows: Some(rows(meta)),
        columns: Some(columns(meta)),
        cells: Vec::new(),
        whole: true,
    };
    if let Some(cells) = cells_of(meta) {
        for key in cells.keys() {
            if let (Some(at), Some(held)) = (parse_cell_key(&key), cell(&cells, &key)) {
                read.cells.push((at, held));
            }
        }
    }
    read
}

/// The cells at `keys`, each as it is now; one with nothing is empty.
pub fn cells(meta: &LoroMap, keys: impl IntoIterator<Item = CellKey>) -> Vec<(CellKey, CellRead)> {
    let Some(cells) = cells_of(meta) else {
        return keys.into_iter().map(|key| (key, CellRead::Text(Default::default()))).collect();
    };
    keys.into_iter()
        .map(|key| {
            let held = cell(&cells, &cell_key(key));
            (key, held.unwrap_or(CellRead::Text(Default::default())))
        })
        .collect()
}

/// Every row and column ID the table's objects name: in its lists and
/// in the keys of its cells, those of removed rows and columns too, so
/// that an ID source can skip them all.
pub fn every_id(meta: &LoroMap) -> Vec<u128> {
    let mut out = ids(rows_of(meta));
    out.extend(ids(columns_of(meta)));
    if let Some(cells) = cells_of(meta) {
        for key in cells.keys() {
            if let Some(at) = parse_cell_key(&key) {
                out.extend([at.row.0, at.column.0]);
            }
        }
    }
    out
}

/// What a change named in a table.
#[derive(Default)]
pub struct Named {
    /// The rows, the columns or a column's settings.
    pub lists: bool,
    /// Cell keys whose text or entry changed.
    pub cells: Vec<String>,
}

/// What changed of `old`, read again: the lists and settings when a
/// change named them, then with the cells of rows and columns that are
/// new in them, and the cells named.
pub fn named(meta: &LoroMap, old: &Table, named: &Named) -> TableRead {
    let mut read = TableRead::default();
    let mut keys: Vec<CellKey> = named.cells.iter().filter_map(|key| parse_cell_key(key)).collect();
    if named.lists {
        let (rows, columns) = (rows(meta), columns(meta));
        let new_rows: Vec<RowId> = rows.iter().copied().filter(|row| !old.has_row(*row)).collect();
        let had: HashSet<ColumnId> = old.columns().iter().map(|column| column.id).collect();
        let new_columns: Vec<ColumnId> =
            columns.iter().map(|column| column.id).filter(|id| !had.contains(id)).collect();
        for row in &new_rows {
            keys.extend(columns.iter().map(|column| CellKey::new(*row, column.id)));
        }
        for column in &new_columns {
            keys.extend(rows.iter().map(|row| CellKey::new(*row, *column)));
        }
        read.rows = Some(rows);
        read.columns = Some(columns);
    }
    read.cells = cells(meta, keys);
    read
}
