// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Anchors in a table cell's text (B33): they follow edits in their
//! cell and moves of their row and column, resolve to `None` while
//! their row or column is out of its list and again once it is back,
//! and always land on a grapheme boundary.

#[path = "tables/support.rs"]
mod support;

use editor_model::*;
use editor_store::{Anchor, CellPosition, Store};
use support::*;

fn at(cell: CellKey, offset: usize) -> CellPosition {
    CellPosition { table: TABLE, cell, offset, affinity: Affinity::After }
}

fn anchor(store: &Store, cell: CellKey, offset: usize) -> Anchor {
    store.cell_anchor(TABLE, cell, offset, Affinity::After).expect("an anchor")
}

#[test]
fn a_cell_anchor_follows_edits_in_its_cell() {
    let mut store = store_with(1, 2, 2);
    edit(&mut store, write(key(1, 1), 0..3, "hello world"));
    let held = anchor(&store, key(1, 1), 6);
    assert_eq!(held.block(), TABLE);
    assert_eq!(held.cell(), Some(key(1, 1)));
    assert_eq!(store.resolve_cell(&held), Some(at(key(1, 1), 6)));
    // Text put in before it moves it on; after it, leaves it.
    edit(&mut store, write(key(1, 1), 0..0, ">> "));
    edit(&mut store, write(key(1, 1), 14..14, "!"));
    assert_eq!(text(&store, key(1, 1)), ">> hello world!");
    assert_eq!(store.resolve_cell(&held), Some(at(key(1, 1), 9)));
    // Edits in another cell, or in another block, leave it.
    edit(&mut store, write(key(1, 0), 0..0, "long text before"));
    edit(
        &mut store,
        Op::ReplaceText { id: BlockId(11), range: 0..0, with: InlineText::plain("x") },
    );
    assert_eq!(store.resolve_cell(&held), Some(at(key(1, 1), 9)));
    // Text taken out before it pulls it back.
    edit(&mut store, write(key(1, 1), 0..3, ""));
    assert_eq!(store.resolve_cell(&held), Some(at(key(1, 1), 6)));
}

#[test]
fn a_cell_anchor_follows_moves_of_its_row_and_column() {
    let mut store = store_with(1, 3, 3);
    let held = anchor(&store, key(0, 0), 2);
    edit(&mut store, Op::MoveRow { table: TABLE, row: row(0), index: 2 });
    edit(&mut store, Op::MoveColumn { table: TABLE, column: col(0), index: 1 });
    edit(&mut store, Op::InsertRow { table: TABLE, index: 0, row: row(7) });
    assert_eq!(table(&store).row_index(row(0)), Some(3));
    assert_eq!(store.resolve_cell(&held), Some(at(key(0, 0), 2)));
    edit(&mut store, write(key(0, 0), 0..0, "a"));
    assert_eq!(store.resolve_cell(&held), Some(at(key(0, 0), 3)));
}

#[test]
fn a_removed_row_or_column_gives_none_until_it_comes_back() {
    let mut store = store_with(1, 2, 2);
    let held = anchor(&store, key(1, 1), 3);
    edit(&mut store, Op::RemoveRow { table: TABLE, row: row(1) });
    assert_eq!(store.resolve_cell(&held), None);
    store.undo().expect("undoes");
    assert_eq!(store.resolve_cell(&held), Some(at(key(1, 1), 3)));
    edit(&mut store, Op::RemoveColumn { table: TABLE, column: col(1) });
    assert_eq!(store.resolve_cell(&held), None);
    store.undo().expect("undoes");
    assert_eq!(store.resolve_cell(&held), Some(at(key(1, 1), 3)));
    // The table removed, and brought back.
    edit(&mut store, Op::RemoveBlock { id: TABLE });
    assert_eq!(store.resolve_cell(&held), None);
    store.undo().expect("undoes");
    assert_eq!(store.resolve_cell(&held), Some(at(key(1, 1), 3)));
}

#[test]
fn text_typed_elsewhere_in_a_removed_row_is_followed_when_it_comes_back() {
    let mut one = store_with(1, 2, 2);
    let mut two = replica_of(&one, 2);
    let held = anchor(&one, key(1, 0), 3);
    edit(&mut one, Op::RemoveRow { table: TABLE, row: row(1) });
    edit(&mut two, write(key(1, 0), 0..0, "new "));
    sync(&mut one, &mut two);
    assert_eq!(one.resolve_cell(&held), None);
    one.undo().expect("undoes");
    assert_eq!(text(&one, key(1, 0)), "new 1.0");
    assert_eq!(one.resolve_cell(&held), Some(at(key(1, 0), 7)));
}

#[test]
fn a_cell_anchor_resolves_to_a_grapheme_boundary() {
    let mut store = store_with(1, 1, 1);
    // Two regional indicators around an "x": taking the "x" out makes
    // them one flag, with the anchor inside it.
    edit(&mut store, write(key(0, 0), 0..3, "\u{1f1e9}x\u{1f1ea}"));
    let held = anchor(&store, key(0, 0), 4);
    edit(&mut store, write(key(0, 0), 4..5, ""));
    assert_eq!(store.resolve_cell(&held), Some(at(key(0, 0), 0)));
    // A letter and an accent brought together by edits on two replicas.
    let mut one = store_with(1, 1, 1);
    edit(&mut one, write(key(0, 0), 0..3, "ab"));
    let mut two = replica_of(&one, 2);
    let held = anchor(&one, key(0, 0), 1);
    edit(&mut two, write(key(0, 0), 2..2, "\u{301}"));
    edit(&mut one, write(key(0, 0), 1..2, ""));
    sync(&mut one, &mut two);
    assert_eq!(text(&one, key(0, 0)), "a\u{301}");
    assert_eq!(one.resolve_cell(&held), Some(at(key(0, 0), 0)));
}

#[test]
fn a_cell_anchor_is_taken_only_where_a_caret_can_be() {
    let mut store = store_with(1, 2, 2);
    edit(&mut store, Op::InsertRow { table: TABLE, index: 2, row: row(5) });
    edit(&mut store, write(key(0, 0), 0..3, "e\u{301}"));
    let take =
        |store: &Store, cell, offset| store.cell_anchor(TABLE, cell, offset, Affinity::After);
    // Inside a grapheme, past the end, or a cell not in the table.
    assert!(take(&store, key(0, 0), 1).is_none());
    assert!(take(&store, key(0, 1), 4).is_none());
    assert!(take(&store, key(9, 0), 0).is_none());
    assert!(take(&store, key(0, 9), 0).is_none());
    // A block that is not a table, and a block that is not there.
    assert!(store.cell_anchor(BlockId(11), key(0, 0), 0, Affinity::After).is_none());
    assert!(store.cell_anchor(BlockId(99), key(0, 0), 0, Affinity::After).is_none());
    // An empty cell, never written: at its start only.
    assert!(take(&store, key(5, 0), 1).is_none());
    let empty = take(&store, key(5, 0), 0).expect("an anchor in an empty cell");
    assert_eq!(store.resolve_cell(&empty), Some(at(key(5, 0), 0)));
    edit(&mut store, write(key(5, 0), 0..0, "typed"));
    assert_eq!(store.resolve_cell(&empty), Some(at(key(5, 0), 0)));
    // The affinity is kept.
    let before = store.cell_anchor(TABLE, key(0, 1), 1, Affinity::Before).unwrap();
    assert_eq!(store.resolve_cell(&before).unwrap().affinity, Affinity::Before);
}

#[test]
fn cell_anchors_and_text_anchors_resolve_only_their_own_way() {
    let store = store_with(1, 1, 1);
    let held = anchor(&store, key(0, 0), 1);
    assert_eq!(store.resolve(&held), None);
    let in_text = store.anchor(Position::new(BlockId(11), 2)).unwrap();
    assert_eq!(in_text.cell(), None);
    assert_eq!(store.resolve_cell(&in_text), None);
    assert_eq!(store.resolve(&in_text), Some(Position::new(BlockId(11), 2)));
}

#[test]
fn a_held_back_cell_takes_no_anchor_and_resolves_none_until_released() {
    let limits = Limits { cell_text_bytes: 4, ..Limits::DEFAULT };
    let mut one = store_with(1, 1, 2);
    let held = anchor(&one, key(0, 1), 3);
    let bytes = held.encode();
    edit(&mut one, write(key(0, 1), 0..0, "much longer than sixteen"));
    let mut two = open_under(&one, 2, &limits);
    // Before its row is read the cell is known to be held back for
    // what it holds, and its neighbour's text is read from the replica.
    assert!(two.row_pending(TABLE, row(0)));
    assert!(two.cell_anchor(TABLE, key(0, 1), 0, Affinity::After).is_none());
    assert!(two.cell_anchor(TABLE, key(0, 0), 1, Affinity::After).is_some());
    two.read_rows(TABLE, &[row(0)]);
    assert!(table(&two).held_back(key(0, 1)));
    assert!(two.cell_anchor(TABLE, key(0, 1), 0, Affinity::After).is_none());
    assert!(two.decode_anchor(&bytes).is_none());
    // Its neighbour is not held back.
    assert!(two.cell_anchor(TABLE, key(0, 0), 1, Affinity::After).is_some());
    // Cut down elsewhere, the cell is released and the anchor found.
    edit(&mut one, write(key(0, 1), 0..24, ""));
    two.import(&one.export_since(&two.version()).unwrap()).unwrap();
    let there = two.decode_anchor(&bytes).expect("decodes once released");
    assert_eq!(two.resolve_cell(&there), Some(at(key(0, 1), 3)));
    assert_eq!(one.resolve_cell(&held), Some(at(key(0, 1), 3)));
}
