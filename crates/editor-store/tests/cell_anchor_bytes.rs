// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cell anchors as bytes, version 2 (B33): they decode to the same
//! place, travel to another replica and follow its edits there, and
//! damaged or foreign bytes give `None` without a panic.

#[path = "tables/support.rs"]
mod support;

use editor_model::*;
use editor_store::{CellPosition, Store};
use support::*;

fn at(cell: CellKey, offset: usize) -> CellPosition {
    CellPosition { table: TABLE, cell, offset, affinity: Affinity::After }
}

fn bytes_at(store: &Store, cell: CellKey, offset: usize) -> Vec<u8> {
    store.cell_anchor(TABLE, cell, offset, Affinity::After).expect("an anchor").encode()
}

#[test]
fn a_cell_anchor_is_written_as_version_2() {
    let mut store = store_with(1, 2, 2);
    edit(&mut store, write(key(1, 0), 0..3, "a\u{1f469}\u{200d}\u{1f467} e\u{301}"));
    let text = text(&store, key(1, 0));
    for offset in (0..=text.len()).filter(|n| is_grapheme_boundary(&text, *n)) {
        for affinity in [Affinity::Before, Affinity::After] {
            let anchor = store.cell_anchor(TABLE, key(1, 0), offset, affinity).unwrap();
            let bytes = anchor.encode();
            assert_eq!(bytes[0], 2, "version");
            assert_eq!(bytes[1..17], TABLE.0.to_le_bytes());
            assert_eq!(bytes[17..33], row(1).0.to_le_bytes());
            assert_eq!(bytes[33..49], col(0).0.to_le_bytes());
            assert_eq!(bytes[49], u8::from(affinity == Affinity::After));
            assert_eq!(bytes[50..58], (offset as u64).to_le_bytes());
            let len = u32::from_le_bytes(bytes[58..62].try_into().unwrap()) as usize;
            assert_eq!(bytes.len(), 62 + len);
            let back = store.decode_anchor(&bytes).unwrap();
            assert_eq!(back.cell(), Some(key(1, 0)));
            let want = CellPosition { table: TABLE, cell: key(1, 0), offset, affinity };
            assert_eq!(store.resolve_cell(&back), Some(want));
            assert_eq!(back.encode(), bytes);
        }
    }
    // An empty cell, never written.
    edit(&mut store, Op::InsertRow { table: TABLE, index: 0, row: row(5) });
    let bytes = bytes_at(&store, key(5, 1), 0);
    assert_eq!(store.resolve_cell(&store.decode_anchor(&bytes).unwrap()), Some(at(key(5, 1), 0)));
}

#[test]
fn two_replicas_exchange_a_cell_anchor() {
    let mut one = store_with(1, 3, 2);
    let mut two = replica_of(&one, 2);
    edit(&mut one, write(key(2, 1), 0..3, "hello world"));
    sync(&mut one, &mut two);
    let bytes = bytes_at(&one, key(2, 1), 6);
    let there = two.decode_anchor(&bytes).unwrap();
    assert_eq!(two.resolve_cell(&there), Some(at(key(2, 1), 6)));
    // Text typed before it on either replica, and the row moved on one,
    // carry it along.
    edit(&mut one, write(key(2, 1), 0..0, ">> "));
    edit(&mut two, write(key(2, 1), 5..5, ","));
    edit(&mut two, Op::MoveRow { table: TABLE, row: row(2), index: 0 });
    sync(&mut one, &mut two);
    assert_eq!(text(&two, key(2, 1)), ">> hello, world");
    assert_eq!(table(&two).row_index(row(2)), Some(0));
    assert_eq!(two.resolve_cell(&there), Some(at(key(2, 1), 10)));
    // Decoded after the edits, it is still at "world".
    let late = two.decode_anchor(&bytes).unwrap();
    assert_eq!(two.resolve_cell(&late), Some(at(key(2, 1), 10)));
    // The row removed on one replica, then brought back.
    edit(&mut one, Op::RemoveRow { table: TABLE, row: row(2) });
    sync(&mut one, &mut two);
    assert_eq!(two.resolve_cell(&there), None);
    assert!(two.decode_anchor(&bytes).is_none(), "the cell is not in the table");
    one.undo().expect("undoes");
    sync(&mut one, &mut two);
    assert_eq!(two.resolve_cell(&there), Some(at(key(2, 1), 10)));
}

#[test]
fn a_marker_for_text_not_received_yet_decodes_after_the_merge() {
    let mut one = store_with(1, 1, 1);
    let mut two = replica_of(&one, 2);
    edit(&mut one, write(key(0, 0), 3..3, " more"));
    let bytes = bytes_at(&one, key(0, 0), 6);
    assert!(two.decode_anchor(&bytes).is_none());
    sync(&mut one, &mut two);
    let there = two.decode_anchor(&bytes).unwrap();
    assert_eq!(two.resolve_cell(&there), Some(at(key(0, 0), 6)));
}

#[test]
fn foreign_bytes_give_none() {
    let mut store = store_with(1, 2, 2);
    edit(&mut store, Op::InsertRow { table: TABLE, index: 2, row: row(5) });
    let bytes = bytes_at(&store, key(0, 0), 2);
    let with = |range: std::ops::Range<usize>, value: u128| {
        let mut out = bytes.clone();
        out[range].copy_from_slice(&value.to_le_bytes());
        out
    };
    // The marker under another cell, row, column, table or block.
    assert!(store.decode_anchor(&with(17..33, row(1).0)).is_none(), "another cell's row");
    assert!(store.decode_anchor(&with(33..49, col(1).0)).is_none(), "another cell's column");
    assert!(store.decode_anchor(&with(17..33, row(5).0)).is_none(), "an empty cell");
    assert!(store.decode_anchor(&with(17..33, row(9).0)).is_none(), "no such row");
    assert!(store.decode_anchor(&with(1..17, 11)).is_none(), "a block that is no table");
    assert!(store.decode_anchor(&with(1..17, 99)).is_none(), "no such block");
    // A cell's marker in version 1 bytes, and a block's in version 2.
    let mut as_v1 = vec![1];
    as_v1.extend_from_slice(&bytes[1..17]);
    as_v1.extend_from_slice(&bytes[49..]);
    assert!(store.decode_anchor(&as_v1).is_none());
    let block = store.anchor(Position::new(BlockId(11), 2)).unwrap().encode();
    let mut as_v2 = vec![2];
    as_v2.extend_from_slice(&TABLE.0.to_le_bytes());
    as_v2.extend_from_slice(&bytes[17..49]);
    as_v2.extend_from_slice(&block[17..]);
    assert!(store.decode_anchor(&as_v2).is_none());
    // A table the other replica does not hold.
    let other = Store::new(registry(), 2);
    assert!(other.decode_anchor(&bytes).is_none());
}

#[test]
fn damaged_and_unknown_bytes_give_none() {
    let mut store = store_with(1, 2, 2);
    edit(&mut store, write(key(0, 0), 0..3, "e\u{301}x"));
    let bytes = bytes_at(&store, key(0, 0), 3);
    for version in [0, 3, 255] {
        let mut other = bytes.clone();
        other[0] = version;
        assert!(store.decode_anchor(&other).is_none(), "version {version}");
    }
    // Every truncation, and extra bytes.
    for len in 0..bytes.len() {
        assert!(store.decode_anchor(&bytes[..len]).is_none(), "{len} bytes");
    }
    let mut longer = bytes.clone();
    longer.push(0);
    assert!(store.decode_anchor(&longer).is_none());
    // An affinity that is not one, and a marker length past the end.
    let mut bad = bytes.clone();
    bad[49] = 2;
    assert!(store.decode_anchor(&bad).is_none());
    let mut bad = bytes.clone();
    bad[58..62].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(store.decode_anchor(&bad).is_none());
    // Without a marker the offset must be a boundary of the cell's text.
    let mut bare = bytes[..58].to_vec();
    bare.extend_from_slice(&0u32.to_le_bytes());
    assert!(store.decode_anchor(&bare).is_some());
    bare[50..58].copy_from_slice(&1u64.to_le_bytes());
    assert!(store.decode_anchor(&bare).is_none(), "inside a grapheme");
    // Every single byte flipped: whatever decodes resolves to a
    // boundary of a cell's text.
    for at in 0..bytes.len() {
        for flip in [0x01, 0x80, 0xff] {
            let mut bad = bytes.clone();
            bad[at] ^= flip;
            let Some(anchor) = store.decode_anchor(&bad) else { continue };
            if let Some(found) = store.resolve_cell(&anchor) {
                let text = text(&store, found.cell);
                assert!(is_grapheme_boundary(&text, found.offset), "{bad:?}");
            }
        }
    }
}
