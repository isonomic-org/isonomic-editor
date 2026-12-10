// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The replicated form of a table (B33). A table block's map holds,
//! beside its own keys, three objects the replication library derives
//! from the map and their key alone, so two replicas that make one at
//! once make the same object: `rows` and `cols`, movable lists of row
//! and column IDs, and `cells`, a map from a cell's key to its text,
//! each such a child of `cells` too. Column settings are plain values
//! on the block's own map, under `col:<column>:width` and
//! `col:<column>:align`.

pub mod census;
pub mod lazy;
pub mod read;
pub mod write;

use editor_model::{Align, CellKey, ColumnId, RowId};
use loro::{
    Container, ContainerID, ContainerTrait as _, ContainerType, LoroMap, LoroMovableList, LoroText,
    ValueOrContainer,
};

pub const ROWS: &str = "rows";
pub const COLUMNS: &str = "cols";
pub const CELLS: &str = "cells";
const SETTING: &str = "col:";

const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// The 16 bytes of an ID in 22 characters of URL-safe base 64.
pub fn encode(id: u128) -> String {
    let bytes = id.to_be_bytes();
    let mut out = String::with_capacity(22);
    for chunk in bytes.chunks(3) {
        let mut word = [0u8; 3];
        word[..chunk.len()].copy_from_slice(chunk);
        let n = u32::from_be_bytes([0, word[0], word[1], word[2]]);
        let digits = chunk.len() + 1;
        for at in 0..digits {
            out.push(DIGITS[(n >> (18 - 6 * at) & 63) as usize] as char);
        }
    }
    out
}

/// An ID from its 22 characters; `None` for anything else.
pub fn decode(text: &str) -> Option<u128> {
    let bytes = text.as_bytes();
    if bytes.len() != 22 {
        return None;
    }
    let mut out: u128 = 0;
    for (at, byte) in bytes.iter().enumerate() {
        let digit = DIGITS.iter().position(|d| d == byte)? as u128;
        if at == 21 {
            // The last digit holds two bits of the ID and four of none.
            if digit & 15 != 0 {
                return None;
            }
            out = (out << 2) | (digit >> 4);
        } else {
            out = (out << 6) | digit;
        }
    }
    Some(out)
}

/// A cell's key in `cells`: its row's ID, then its column's.
pub fn cell_key(key: CellKey) -> String {
    let mut out = encode(key.row.0);
    out.push_str(&encode(key.column.0));
    out
}

pub fn parse_cell_key(text: &str) -> Option<CellKey> {
    let (row, column) = (text.get(..22)?, text.get(22..)?);
    Some(CellKey::new(RowId(decode(row)?), ColumnId(decode(column)?)))
}

pub fn setting_key(column: ColumnId, which: &str) -> String {
    format!("{SETTING}{}:{which}", encode(column.0))
}

pub fn align_name(align: Align) -> &'static str {
    match align {
        Align::Center => "center",
        Align::Right => "right",
        _ => "left",
    }
}

pub fn align_of(name: &str) -> Option<Align> {
    match name {
        "left" => Some(Align::Left),
        "center" => Some(Align::Center),
        "right" => Some(Align::Right),
        _ => None,
    }
}

/// What `key` of `map` holds, when it is the mergeable child of that
/// kind the library derives from the map and the key: found without
/// asking for it, since asking over another kind would replace it.
fn mergeable(map: &LoroMap, key: &str, kind: ContainerType) -> Option<Container> {
    let ValueOrContainer::Container(child) = map.get(key)? else { return None };
    (child.id() == ContainerID::new_mergeable(&map.id(), key, kind)).then_some(child)
}

pub fn rows_of(meta: &LoroMap) -> Option<LoroMovableList> {
    match mergeable(meta, ROWS, ContainerType::MovableList)? {
        Container::MovableList(list) => Some(list),
        _ => None,
    }
}

pub fn columns_of(meta: &LoroMap) -> Option<LoroMovableList> {
    match mergeable(meta, COLUMNS, ContainerType::MovableList)? {
        Container::MovableList(list) => Some(list),
        _ => None,
    }
}

pub fn cells_of(meta: &LoroMap) -> Option<LoroMap> {
    match mergeable(meta, CELLS, ContainerType::Map)? {
        Container::Map(map) => Some(map),
        _ => None,
    }
}

/// What a cell key holds.
pub enum Slot {
    /// Nothing: an empty cell whose text was never made.
    Empty,
    /// The cell's text.
    Text(LoroText),
    /// Anything else, which the cell does not read.
    Other,
}

pub fn slot(cells: &LoroMap, key: &str) -> Slot {
    match cells.get(key) {
        None => Slot::Empty,
        Some(held) => slot_of(&cells.id(), key, held),
    }
}

/// What a key of `cells`, whose ID is `parent`, holds, given what the
/// map gave for it.
pub fn slot_of(parent: &ContainerID, key: &str, held: ValueOrContainer) -> Slot {
    match held {
        ValueOrContainer::Container(Container::Text(text))
            if text.id() == ContainerID::new_mergeable(parent, key, ContainerType::Text) =>
        {
            Slot::Text(text)
        }
        _ => Slot::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_take_22_characters_and_come_back() {
        for id in [0, 1, u128::MAX, 0x0123_4567_89ab_cdef_fedc_ba98_7654_3210, 1 << 64] {
            let text = encode(id);
            assert_eq!(text.len(), 22);
            assert_eq!(decode(&text), Some(id), "{text}");
        }
        assert_eq!(decode("short"), None);
        assert_eq!(decode("AAAAAAAAAAAAAAAAAAAAAB"), None);
        assert_eq!(decode("AAAAAAAAAAAAAAAAAAAA*A"), None);
        let key = CellKey::new(RowId(7), ColumnId(u128::MAX));
        assert_eq!(cell_key(key).len(), 44);
        assert_eq!(parse_cell_key(&cell_key(key)), Some(key));
        assert_eq!(parse_cell_key("é"), None);
        assert_eq!(setting_key(ColumnId(5), "width").len(), 32);
    }
}
