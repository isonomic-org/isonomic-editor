// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading a table from the replica, whole or only what a change
//! named, by the read rules of B36 and the limits of B35: rows and
//! columns past their limits are left out, with their cells, and a
//! cell held past four times a cell's limits reads as held back.
//! Nothing here writes.

use std::collections::HashSet;

use editor_model::{
    CellKey, CellRead, Column, ColumnId, Limits, RowId, Table, TableRead, width_fits,
};
use loro::{ContainerTrait as _, LoroMap, LoroMovableList, LoroValue, ValueOrContainer};

use super::lazy::Unread;
use super::{
    Slot, align_of, cell_key, cells_of, columns_of, decode, parse_cell_key, rows_of, setting_key,
    slot, slot_of,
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

/// The first `most` IDs of a list, each at its first place.
fn first(list: Option<LoroMovableList>, most: usize) -> Vec<u128> {
    let mut seen = HashSet::new();
    let mut out = ids(list);
    out.retain(|id| seen.insert(*id));
    out.truncate(most);
    out
}

/// How many IDs a list holds, each counted once, up to one past `most`.
pub fn listed(list: Option<LoroMovableList>, most: usize) -> usize {
    match &list {
        Some(held) if held.len() > most => first(list, most.saturating_add(1)).len(),
        _ => 0,
    }
}

/// The rows in the document: those after the limit's in list order
/// stay in the replica only.
pub fn rows(meta: &LoroMap, limits: &Limits) -> Vec<RowId> {
    first(rows_of(meta), limits.table_rows).into_iter().map(RowId).collect()
}

/// How many cell objects the table's replica holds, empty and orphaned
/// ones included.
pub fn objects(meta: &LoroMap) -> usize {
    cells_of(meta).map_or(0, |cells| cells.len())
}

/// The columns in the document with their settings; those after the
/// limit's stay in the replica only. A setting that does not fit reads
/// as absent.
pub fn columns(meta: &LoroMap, limits: &Limits) -> Vec<Column> {
    let value = |key: String| match meta.get(&key) {
        Some(ValueOrContainer::Value(value)) => Some(value),
        _ => None,
    };
    first(columns_of(meta), limits.table_columns)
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

/// What one cell key holds, as the model reads it. Text past four
/// times a cell's limit on text is not decoded.
fn cell(held: Slot, limits: &Limits) -> Option<CellRead> {
    super::lazy::looked_at();
    let ceiling = limits.ceiling.max(1);
    match held {
        Slot::Empty => None,
        Slot::Text(text) if text.len_utf8() > limits.cell_text_bytes.saturating_mul(ceiling) => {
            Some(CellRead::Held)
        }
        Slot::Text(text) => {
            let text = text_of(&text);
            if text.runs().len() > limits.cell_runs.saturating_mul(ceiling) {
                Some(CellRead::Held)
            } else {
                Some(CellRead::Text(text))
            }
        }
        Slot::Other => Some(CellRead::Held),
    }
}

/// The rows, columns and settings alone, as opening a document reads
/// them (B36): the cells are read later.
pub fn lists(meta: &LoroMap, limits: &Limits) -> TableRead {
    TableRead {
        rows: Some(rows(meta, limits)),
        columns: Some(columns(meta, limits)),
        ..TableRead::default()
    }
}

/// The whole table. A block without the three objects reads as an
/// empty table.
pub fn whole(meta: &LoroMap, limits: &Limits) -> TableRead {
    let mut read = TableRead {
        rows: Some(rows(meta, limits)),
        columns: Some(columns(meta, limits)),
        whole: true,
        ..TableRead::default()
    };
    if let Some(cells) = cells_of(meta) {
        let rows: HashSet<RowId> = read.rows.iter().flatten().copied().collect();
        let columns: HashSet<ColumnId> =
            read.columns.iter().flatten().map(|column| column.id).collect();
        let parent = cells.id();
        cells.for_each(|key, held| {
            // Cells of rows and columns not in the document are not
            // decoded.
            let Some(at) = parse_cell_key(key) else { return };
            if !rows.contains(&at.row) || !columns.contains(&at.column) {
                return;
            }
            if let Some(held) = cell(slot_of(&parent, key, held), limits) {
                read.cells.push((at, held));
            }
        });
    }
    read
}

/// The cells at `keys`, each as it is now; one with nothing is empty.
pub fn cells(
    meta: &LoroMap,
    keys: impl IntoIterator<Item = CellKey>,
    limits: &Limits,
) -> Vec<(CellKey, CellRead)> {
    let Some(cells) = cells_of(meta) else {
        return keys.into_iter().map(|key| (key, CellRead::Text(Default::default()))).collect();
    };
    keys.into_iter()
        .map(|key| {
            let held = cell(slot(&cells, &cell_key(key)), limits);
            (key, held.unwrap_or(CellRead::Text(Default::default())))
        })
        .collect()
}

/// Every row and column ID the table's objects name: in its lists and
/// in the keys of its cells, those of removed rows and columns too, so
/// that an ID source can skip them all.
pub fn every_id(meta: &LoroMap) -> Vec<u128> {
    let mut out = listed_ids(meta);
    if let Some(cells) = cells_of(meta) {
        for key in cells.keys() {
            if let Some(at) = parse_cell_key(&key) {
                out.extend([at.row.0, at.column.0]);
            }
        }
    }
    out
}

/// Every row and column ID in the table's lists, those past a limit
/// included.
pub fn listed_ids(meta: &LoroMap) -> Vec<u128> {
    let mut out = ids(rows_of(meta));
    out.extend(ids(columns_of(meta)));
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
/// new in them, and the cells named. The cells of a new column in a row
/// not read yet are left for that row's read.
pub fn named(
    meta: &LoroMap,
    old: &Table,
    named: &Named,
    limits: &Limits,
    unread: Option<&Unread>,
) -> TableRead {
    let mut read = TableRead::default();
    let mut keys: Vec<CellKey> = named.cells.iter().filter_map(|key| parse_cell_key(key)).collect();
    if named.lists {
        let (rows, columns) = (rows(meta, limits), columns(meta, limits));
        let new_rows: Vec<RowId> = rows.iter().copied().filter(|row| !old.has_row(*row)).collect();
        let had: HashSet<ColumnId> = old.columns().iter().map(|column| column.id).collect();
        let new_columns: Vec<ColumnId> =
            columns.iter().map(|column| column.id).filter(|id| !had.contains(id)).collect();
        for row in &new_rows {
            keys.extend(columns.iter().map(|column| CellKey::new(*row, column.id)));
        }
        let is_read = |row: &&RowId| unread.is_none_or(|unread| !unread.has(**row));
        for column in &new_columns {
            keys.extend(rows.iter().filter(is_read).map(|row| CellKey::new(*row, *column)));
        }
        read.rows = Some(rows);
        read.columns = Some(columns);
    }
    read.cells = cells(meta, keys, limits);
    read
}
