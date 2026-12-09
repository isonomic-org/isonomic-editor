// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Writing a table's operations to the replica. The model has accepted
//! each one, and the entries it needs were made first ([`entries`]).

use editor_model::{CellKey, Column, ColumnSetting, Op, TableDraft};
use loro::{LoroError, LoroMap, LoroMovableList, LoroResult, LoroText, LoroValue};

use super::{
    COLUMNS, ROWS, Slot, align_name, cell_key, cells_of, columns_of, decode, encode, rows_of,
    setting_key, slot,
};
use crate::write::{insert_rich, mark, unmark};

fn refused(what: &str) -> LoroError {
    LoroError::ArgErr(format!("the table's {what} is not where it should be").into())
}

/// An entry a table edit needs before it is written: the table's three
/// objects, or a cell's text.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Entry {
    Objects,
    Cell(String),
}

/// Whether a key that should hold a mergeable object holds nothing, so
/// that it can take one: a key holding anything else is refused.
fn free_or_ours(meta: &LoroMap, key: &str, ours: bool) -> LoroResult<bool> {
    match (meta.get(key).is_some(), ours) {
        (_, true) => Ok(false),
        (false, false) => Ok(true),
        (true, false) => Err(refused(key)),
    }
}

/// The entries `op` needs on a table block already in the replica,
/// found without writing; refused when a key holds something other
/// than what it should, which a table edit never replaces.
pub fn needs(meta: &LoroMap, op: &Op, out: &mut Vec<Entry>) -> LoroResult<()> {
    if !op.is_table_edit() {
        return Ok(());
    }
    let missing = free_or_ours(meta, ROWS, rows_of(meta).is_some())?
        | free_or_ours(meta, COLUMNS, columns_of(meta).is_some())?
        | free_or_ours(meta, super::CELLS, cells_of(meta).is_some())?;
    if missing && !out.contains(&Entry::Objects) {
        out.push(Entry::Objects);
    }
    let Some(cell) = op.cell() else { return Ok(()) };
    let key = cell_key(cell);
    let empty = match cells_of(meta) {
        Some(cells) => match slot(&cells, &key) {
            Slot::Empty => true,
            Slot::Text(_) => false,
            Slot::Other => return Err(refused("cell")),
        },
        None => true,
    };
    let entry = Entry::Cell(key);
    if empty && !out.contains(&entry) {
        out.push(entry);
    }
    Ok(())
}

/// Makes one entry.
pub fn make(meta: &LoroMap, entry: &Entry) -> LoroResult<()> {
    match entry {
        Entry::Objects => {
            meta.ensure_mergeable_movable_list(ROWS)?;
            meta.ensure_mergeable_movable_list(COLUMNS)?;
            meta.ensure_mergeable_map(super::CELLS)?;
        }
        Entry::Cell(key) => {
            meta.ensure_mergeable_map(super::CELLS)?.ensure_mergeable_text(key)?;
        }
    }
    Ok(())
}

fn set_column(meta: &LoroMap, column: &Column) -> LoroResult<()> {
    if let Some(width) = column.width {
        meta.insert(&setting_key(column.id, "width"), width)?;
    }
    if let Some(align) = column.align {
        meta.insert(&setting_key(column.id, "align"), align_name(align))?;
    }
    Ok(())
}

/// Makes a new table block's objects, with what its draft holds; they
/// belong to the step that inserts the block.
pub fn create(meta: &LoroMap, draft: Option<&TableDraft>) -> LoroResult<()> {
    make(meta, &Entry::Objects)?;
    let Some(draft) = draft else { return Ok(()) };
    let (rows, columns) = (lists(meta)?, columns_list(meta)?);
    for row in &draft.rows {
        rows.push(encode(row.0))?;
    }
    for column in &draft.columns {
        columns.push(encode(column.id.0))?;
        set_column(meta, column)?;
    }
    for (key, text) in draft.cells.iter().filter(|(_, text)| !text.is_empty()) {
        insert_rich(&cell_text(meta, *key)?, 0, text)?;
    }
    Ok(())
}

fn lists(meta: &LoroMap) -> LoroResult<LoroMovableList> {
    rows_of(meta).ok_or_else(|| refused(ROWS))
}

fn columns_list(meta: &LoroMap) -> LoroResult<LoroMovableList> {
    columns_of(meta).ok_or_else(|| refused(COLUMNS))
}

/// A cell's text, made when the cell has none: that is only so for a
/// table inserted in the same transaction, whose entries are its own.
fn cell_text(meta: &LoroMap, key: CellKey) -> LoroResult<LoroText> {
    let cells = cells_of(meta).ok_or_else(|| refused("cells"))?;
    let key = cell_key(key);
    match slot(&cells, &key) {
        Slot::Text(text) => Ok(text),
        Slot::Empty => cells.ensure_mergeable_text(&key),
        Slot::Other => Err(refused("cell")),
    }
}

/// Where each ID the model sees sits in the list: its first entry.
/// Entries that are not IDs, and IDs listed again, are passed over.
fn places(list: &LoroMovableList) -> Vec<(usize, u128)> {
    let mut seen = std::collections::HashSet::new();
    let LoroValue::List(items) = list.get_value() else { return Vec::new() };
    items
        .iter()
        .enumerate()
        .filter_map(|(at, item)| match item {
            LoroValue::String(text) => decode(text).map(|id| (at, id)),
            _ => None,
        })
        .filter(|(_, id)| seen.insert(*id))
        .collect()
}

/// Deletes every entry of `id` but the first, from the back.
fn dedupe(list: &LoroMovableList, id: u128) -> LoroResult<()> {
    let LoroValue::List(items) = list.get_value() else { return Ok(()) };
    let at: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| matches!(item, LoroValue::String(text) if decode(text) == Some(id)))
        .map(|(at, _)| at)
        .collect();
    for place in at.iter().skip(1).rev() {
        list.delete(*place, 1)?;
    }
    Ok(())
}

fn insert(list: &LoroMovableList, index: usize, id: u128) -> LoroResult<()> {
    let places = places(list);
    let at = places.get(index).map_or(list.len(), |(at, _)| *at);
    list.insert(at, encode(id))
}

/// Deletes every entry with the ID.
fn remove(list: &LoroMovableList, id: u128) -> LoroResult<()> {
    dedupe(list, id)?;
    if let Some((at, _)) = places(list).into_iter().find(|(_, held)| *held == id) {
        list.delete(at, 1)?;
    }
    Ok(())
}

/// Moves the first entry so that `index` other IDs come before it, and
/// deletes the rest.
fn move_to(list: &LoroMovableList, id: u128, index: usize) -> LoroResult<()> {
    dedupe(list, id)?;
    let places = places(list);
    let Some(from) = places.iter().find(|(_, held)| *held == id).map(|(at, _)| *at) else {
        return Ok(());
    };
    let others: Vec<usize> =
        places.iter().filter(|(_, held)| *held != id).map(|(at, _)| *at).collect();
    let to = match others.get(index) {
        // Before that ID, where it is once this one has left.
        Some(before) if *before > from => before - 1,
        Some(before) => *before,
        None => list.len() - 1,
    };
    if to != from { list.mov(from, to) } else { Ok(()) }
}

/// Writes one table operation to the block's map, with the entries it
/// needs if they were not made before.
pub fn apply(meta: &LoroMap, op: &Op) -> LoroResult<()> {
    let mut wanted = Vec::new();
    needs(meta, op, &mut wanted)?;
    for entry in &wanted {
        make(meta, entry)?;
    }
    match op {
        Op::InsertRow { index, row, .. } => insert(&lists(meta)?, *index, row.0),
        Op::RemoveRow { row, .. } => remove(&lists(meta)?, row.0),
        Op::MoveRow { row, index, .. } => move_to(&lists(meta)?, row.0, *index),
        Op::InsertColumn { index, column, .. } => {
            insert(&columns_list(meta)?, *index, column.id.0)?;
            // A setting left from before is replaced as a whole.
            for which in ["width", "align"] {
                let key = setting_key(column.id, which);
                if meta.get(&key).is_some() {
                    meta.delete(&key)?;
                }
            }
            set_column(meta, column)
        }
        Op::RemoveColumn { column, .. } => remove(&columns_list(meta)?, column.0),
        Op::MoveColumn { column, index, .. } => move_to(&columns_list(meta)?, column.0, *index),
        Op::SetColumn { column, set, .. } => {
            let (which, value): (&str, Option<LoroValue>) = match set {
                ColumnSetting::Width(width) => ("width", width.map(LoroValue::from)),
                ColumnSetting::Align(align) => ("align", align.map(|a| align_name(a).into())),
                _ => return Ok(()),
            };
            let key = setting_key(*column, which);
            match value {
                Some(value) => meta.insert(&key, value),
                None => meta.delete(&key),
            }
        }
        Op::ReplaceCellText { cell, range, with, .. } => {
            let text = cell_text(meta, *cell)?;
            if range.end > range.start {
                text.delete_utf8(range.start, range.end - range.start)?;
            }
            insert_rich(&text, range.start, with)
        }
        Op::AddCellMark { cell, range, mark: add, .. } if range.end > range.start => {
            mark(&cell_text(meta, *cell)?, range.clone(), add)
        }
        Op::RemoveCellMark { cell, range, kind, .. } if range.end > range.start => {
            unmark(&cell_text(meta, *cell)?, range.clone(), kind.key())
        }
        _ => Ok(()),
    }
}
