// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Opening reads no cell text (B36): a row's cells are read when it is
//! asked for, when an edit touches it, or slice by slice, and what is
//! read is what a fresh load that reads everything shows, cells held
//! back past a cell limit included.

use editor_model::*;
use editor_store::{Store, cells_read};

use crate::support::*;

/// A table of `rows` by three columns with text in `filled` only, and a
/// paragraph after it.
fn sparse(rows: u128, filled: &[(u128, u128)]) -> Store {
    let mut store = Store::new(registry(), 1);
    let mut draft = TableDraft::new(
        (0..rows).map(row).collect(),
        (0..3).map(|c| Column::new(col(c))).collect(),
    );
    for (r, c) in filled {
        draft = draft.cell(key(*r, *c), InlineText::plain("x"));
    }
    let table = BlockDraft::new(TABLE, "table").table(draft);
    let after = BlockDraft::new(BlockId(11), kinds::PARAGRAPH).text(InlineText::plain("after"));
    let ops = vec![
        Op::InsertBlock { parent: None, index: 0, block: table },
        Op::InsertBlock { parent: None, index: 1, block: after },
    ];
    store.apply(&tx(ops), None).unwrap();
    store
}

fn pending_rows(store: &Store) -> usize {
    table(store).rows().iter().filter(|r| store.row_pending(TABLE, **r)).count()
}

#[test]
fn opening_fifty_thousand_cells_reads_no_cell_text() {
    let a = store_with(1, 10_000, 5);
    let bytes = a.export_snapshot().unwrap();
    let start = cells_read();
    let mut b = Store::open(registry(), 2, &bytes).unwrap();
    assert_eq!(cells_read() - start, 0, "no cell read at open");
    let t = table(&b);
    assert_eq!((t.rows().len(), t.columns().len(), t.filled()), (10_000, 5, 0));
    assert!(b.pending() && b.table_pending(TABLE));
    assert_eq!(b.snapshot().over_limit(TABLE), None);
    // The first screen reads its rows' cells and no others.
    let screen: Vec<RowId> = (0..100).map(row).collect();
    let start = cells_read();
    let changes = b.read_rows(TABLE, &screen);
    assert_eq!(cells_read() - start, 500);
    assert_eq!(changes.changed, vec![TABLE]);
    assert_eq!(changes.cells.len(), 500);
    assert_eq!(text(&b, key(99, 4)), "99.4");
    assert!(!b.row_pending(TABLE, row(99)) && b.row_pending(TABLE, row(100)));
    // Read again, they cost nothing.
    let start = cells_read();
    assert!(b.read_rows(TABLE, &screen).is_empty());
    assert_eq!(cells_read() - start, 0);
    b.read_all();
    assert!(!b.pending());
    assert_eq!(table(&b), table(&a));
    assert_eq!(b.cell_counts(), a.cell_counts());
}

#[test]
fn reading_more_goes_in_bounded_slices_of_whole_rows() {
    let a = store_with(1, 30, 5);
    let mut b = replica_lazy(&a);
    let mut slices = 0;
    while b.pending() {
        let (start, before) = (cells_read(), pending_rows(&b));
        b.read_more(12);
        // Two rows of five fit in twelve; a third does not.
        assert_eq!(cells_read() - start, 10);
        assert_eq!(before - pending_rows(&b), 2);
        slices += 1;
    }
    assert_eq!(slices, 15);
    assert_eq!(table(&b), table(&a));
    // A budget smaller than a row still reads one.
    let mut c = replica_lazy(&a);
    c.read_more(0);
    assert_eq!(pending_rows(&c), 29);
}

fn replica_lazy(store: &Store) -> Store {
    Store::open(registry(), 7, &store.export_snapshot().unwrap()).unwrap()
}

#[test]
fn rows_read_far_down_are_held_back_exactly() {
    // Nine filled cells under a limit of six: the last row's are held
    // back, and reading that row alone must say so.
    let limits = Limits { table_cells: 6, ..Limits::DEFAULT };
    let a = store_with(1, 3, 3);
    let mut b = open_under(&a, 2, &limits);
    b.read_rows(TABLE, &[row(2)]);
    let t = table(&b);
    for c in 0..3 {
        assert!(t.held_back(key(2, c)), "{c}");
    }
    // The rows before it were read to count them.
    assert!(!b.pending());
    assert_reads_as(&b, &open_read(&a, 3, &limits), "");
    assert_eq!(b.snapshot().over_limit(TABLE), Some("table cells"));
}

#[test]
fn the_document_limit_counts_tables_not_read_before_the_one_read() {
    let limits = Limits { document_cells: 10, ..Limits::DEFAULT };
    let mut a = store_with(1, 3, 3);
    let second = TableDraft::new(vec![row(50)], vec![Column::new(col(50)), Column::new(col(51))])
        .cell(CellKey::new(row(50), col(50)), InlineText::plain("p"))
        .cell(CellKey::new(row(50), col(51)), InlineText::plain("q"));
    let block = BlockDraft::new(BlockId(12), "table").table(second);
    edit(&mut a, Op::InsertBlock { parent: None, index: 2, block });
    let mut b = open_under(&a, 2, &limits);
    b.read_rows(BlockId(12), &[row(50)]);
    let t = b.snapshot().get(BlockId(12)).and_then(|b| b.content.table().cloned()).unwrap();
    assert!(!t.held_back(CellKey::new(row(50), col(50))));
    assert!(t.held_back(CellKey::new(row(50), col(51))));
    assert_reads_as(&b, &open_read(&a, 3, &limits), "");
}

#[test]
fn rows_that_cannot_reach_a_limit_are_not_read_to_count() {
    let limits = Limits { table_cells: 9, ..Limits::DEFAULT };
    let a = store_with(1, 3, 3);
    let mut b = open_under(&a, 2, &limits);
    let start = cells_read();
    b.read_rows(TABLE, &[row(2)]);
    assert_eq!(cells_read() - start, 3);
    assert!(b.row_pending(TABLE, row(0)) && b.row_pending(TABLE, row(1)));
    assert_eq!(text(&b, key(2, 2)), "2.2");
    assert_reads_as(&b, &open_read(&a, 3, &limits), "");
}

#[test]
fn cells_filled_elsewhere_before_a_row_read_hold_it_back_as_a_fresh_load_does() {
    // Five filled cells under a limit of six; the last row is read.
    let limits = Limits { table_cells: 6, ..Limits::DEFAULT };
    let mut a = sparse(4, &[(0, 0), (0, 1), (1, 0), (1, 1), (3, 0)]);
    let mut b = open_under(&a, 2, &limits);
    let start = cells_read();
    b.read_rows(TABLE, &[row(3)]);
    assert_eq!(cells_read() - start, 1);
    // A cell made elsewhere in a row not read here is noted, not read.
    edit(&mut a, write(key(0, 2), 0..0, "y"));
    b.import(&a.export_since(&b.version()).unwrap()).unwrap();
    assert!(b.row_pending(TABLE, row(0)));
    assert!(!table(&b).held_back(key(3, 0)));
    assert_reads_as(&b, &open_read(&a, 3, &limits), "six filled");
    // One more makes seven: the last cell is held back, and the rows
    // before it are read to know it.
    edit(&mut a, write(key(1, 2), 0..0, "z"));
    b.import(&a.export_since(&b.version()).unwrap()).unwrap();
    assert!(table(&b).held_back(key(3, 0)));
    assert!(!b.row_pending(TABLE, row(0)));
    assert_reads_as(&b, &open_read(&a, 3, &limits), "seven filled");
}

#[test]
fn a_remote_keystroke_in_a_row_not_read_is_read_with_the_row() {
    let mut a = store_with(1, 20, 3);
    let mut b = replica_lazy(&a);
    edit(&mut a, write(key(10, 1), 0..0, "y"));
    let start = cells_read();
    b.import(&a.export_since(&b.version()).unwrap()).unwrap();
    assert_eq!(cells_read() - start, 0);
    assert!(b.row_pending(TABLE, row(10)));
    b.read_rows(TABLE, &[row(10)]);
    assert_eq!(text(&b, key(10, 1)), "y10.1");
}

#[test]
fn an_edit_reads_the_row_it_edits_first() {
    let a = store_with(1, 20, 3);
    let mut b = replica_lazy(&a);
    // The whole of the cell's text, which only a read row has.
    let changes = edit(&mut b, write(key(7, 2), 0..3, "new"));
    assert_eq!(text(&b, key(7, 2)), "new");
    assert_eq!(text(&b, key(7, 0)), "7.0");
    assert!(changes.cells.iter().any(|(_, at, _)| *at == key(7, 0)), "the read is reported");
    assert!(b.row_pending(TABLE, row(6)) && !b.row_pending(TABLE, row(7)));
    b.undo().unwrap();
    assert_eq!(text(&b, key(7, 2)), "7.2");
    // A new column reads nothing of rows not read.
    let start = cells_read();
    edit(&mut b, Op::InsertColumn { table: TABLE, index: 0, column: Column::new(col(9)) });
    assert!(cells_read() - start <= 1, "only the read row's new cell");
    b.read_all();
    let fresh = replica_of(&b, 8);
    assert_eq!(table(&b), table(&fresh));
}

#[test]
fn a_first_fill_near_the_limit_reads_everything_so_it_is_refused_exactly() {
    let limits = Limits { table_cells: 9, ..Limits::DEFAULT };
    let a = store_with(1, 3, 3);
    let mut b = open_under(&a, 2, &limits);
    edit(&mut b, write(key(0, 0), 0..3, ""));
    // Eight filled: one more fits, and the rows not read could not
    // take the table past its limit, so they stay unread.
    edit(&mut b, write(key(0, 0), 0..0, "a"));
    assert!(b.pending());
    let more = Op::InsertRow { table: TABLE, index: 3, row: row(3) };
    edit(&mut b, more);
    // A tenth is refused, which only counting every row can tell.
    assert!(b.apply(&tx(vec![write(key(3, 0), 0..0, "b")]), None).is_err());
    assert!(!b.pending());
    assert_eq!(table(&b).filled(), 9);
}

#[test]
fn an_anchor_in_a_row_not_read_is_taken_from_the_replica() {
    let a = store_with(1, 5, 2);
    let b = replica_lazy(&a);
    let anchor = b.cell_anchor(TABLE, key(4, 1), 2, Affinity::After).expect("an anchor");
    assert!(b.row_pending(TABLE, row(4)));
    assert_eq!(b.resolve_cell(&anchor).map(|at| at.offset), Some(2));
    assert!(b.cell_anchor(TABLE, key(4, 1), 9, Affinity::After).is_none());
}

#[test]
fn a_full_read_keeps_what_was_read_and_what_was_not() {
    // Three blocks under a limit of two: the last is left out, so
    // removing one reads the whole document again.
    let limits = Limits { blocks: 2, ..Limits::DEFAULT };
    let mut a = store_with(1, 4, 2);
    let last = BlockDraft::new(BlockId(12), kinds::PARAGRAPH).text(InlineText::plain("last"));
    edit(&mut a, Op::InsertBlock { parent: None, index: 2, block: last });
    let mut b = open_under(&a, 2, &limits);
    b.read_rows(TABLE, &[row(1)]);
    let reads = b.full_reads();
    edit(&mut b, Op::RemoveBlock { id: BlockId(11) });
    assert!(b.full_reads() > reads);
    assert!(b.snapshot().contains(BlockId(12)));
    assert!(!b.row_pending(TABLE, row(1)) && b.row_pending(TABLE, row(0)));
    assert_eq!(text(&b, key(1, 1)), "1.1");
    assert_reads_as(&b, &open_read(&b, 3, &limits), "");
}

#[test]
fn a_table_removed_and_brought_back_by_undo_is_read_whole() {
    let a = store_with(1, 6, 2);
    let mut b = replica_lazy(&a);
    edit(&mut b, Op::RemoveBlock { id: TABLE });
    assert!(!b.pending());
    b.undo().unwrap();
    assert!(!b.pending());
    assert_eq!(table(&b), table(&a));
}

#[test]
fn the_whole_document_reads_every_cell_and_leaves_the_store_as_it_was() {
    let a = store_with(1, 300, 4);
    let mut b = replica_lazy(&a);
    b.read_rows(TABLE, &[row(0), row(1)]);
    let start = cells_read();
    let whole = b.whole();
    assert!(cells_read() - start >= 300 * 4 - 8, "the copy reads the rest");
    let found = whole.get(TABLE).and_then(|block| block.content.table()).unwrap();
    assert_eq!(*found, table(&a));
    assert_eq!(whole.flat(), a.snapshot().flat());
    // The store itself read nothing more.
    assert!(b.pending() && !b.row_pending(TABLE, row(1)) && b.row_pending(TABLE, row(2)));
    assert_eq!(table(&b).filled(), 8);
    // With nothing pending it is the snapshot itself.
    b.read_all();
    let start = cells_read();
    assert_eq!(b.whole().get(TABLE), b.snapshot().get(TABLE));
    assert_eq!(cells_read() - start, 0);
}

#[test]
fn the_whole_document_holds_back_what_a_fresh_load_does() {
    let limits = Limits { table_cells: 50, ..Limits::default() };
    let a = store_with(1, 40, 3);
    let b = open_under(&a, 2, &limits);
    assert!(b.pending());
    let fresh = open_read(&a, 3, &limits);
    let whole = b.whole();
    let (ours, theirs) = (whole.get(TABLE).unwrap(), fresh.snapshot());
    assert_eq!(ours, theirs.get(TABLE).unwrap());
    assert_eq!(whole.over_limit(TABLE), theirs.over_limit(TABLE));
}
