// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The table limits on load and remote update (B35): rows and columns
//! past a limit are left out, filled cells past a cell limit are held
//! back, the table is flagged, and all of it comes in again when an
//! edit here or elsewhere makes room. What a replica shows is always
//! what a fresh load of its bytes under the same limits gives.

use editor_model::*;
use editor_store::Store;

use crate::support::*;

/// Opens what `store` holds under `limits`.
fn open(store: &Store, replica: u64, limits: &Limits) -> Store {
    let bytes = store.export_snapshot().unwrap();
    Store::open_with_limits(registry(), replica, &bytes, limits.clone()).unwrap()
}

/// The snapshot is what a fresh replica under the same limits reads.
#[track_caller]
fn assert_fresh(store: &Store, limits: &Limits) {
    let fresh = open(store, 98, limits).snapshot();
    let ours = store.snapshot();
    assert_eq!(ours.flat(), fresh.flat());
    for id in ours.flat() {
        assert_eq!(ours.get(id), fresh.get(id), "block {id}");
        assert_eq!(ours.over_limit(id), fresh.over_limit(id), "block {id}");
    }
}

fn rows_of(store: &Store) -> Vec<RowId> {
    table(store).rows().to_vec()
}

#[test]
fn rows_past_the_limit_are_left_out_and_come_in_when_room_is_made() {
    let limits = Limits { table_rows: 3, ..Limits::DEFAULT };
    let a = store_with(1, 5, 2);
    let mut b = open(&a, 2, &limits);
    assert_eq!(rows_of(&b), vec![row(0), row(1), row(2)]);
    assert_eq!(text(&b, key(3, 0)), "");
    assert_eq!(b.snapshot().over_limit(TABLE), Some("table rows"));
    assert!(
        b.apply(&tx(vec![Op::InsertRow { table: TABLE, index: 0, row: row(9) }]), None).is_err()
    );
    edit(&mut b, Op::RemoveRow { table: TABLE, row: row(1) });
    assert_eq!(rows_of(&b), vec![row(0), row(2), row(3)]);
    assert_eq!(text(&b, key(3, 0)), "3.0");
    assert_eq!(b.snapshot().over_limit(TABLE), Some("table rows"));
    assert_fresh(&b, &limits);
    edit(&mut b, Op::RemoveRow { table: TABLE, row: row(0) });
    assert_eq!(rows_of(&b), vec![row(2), row(3), row(4)]);
    assert_eq!(b.snapshot().over_limit(TABLE), None);
    assert_fresh(&b, &limits);
}

#[test]
fn columns_past_the_limit_come_in_when_another_replica_makes_room() {
    let limits = Limits { table_columns: 2, ..Limits::DEFAULT };
    let mut a = store_with(1, 2, 4);
    let mut b = open(&a, 2, &limits);
    let ids = |store: &Store| table(store).columns().iter().map(|c| c.id).collect::<Vec<_>>();
    assert_eq!(ids(&b), vec![col(0), col(1)]);
    assert_eq!(b.snapshot().over_limit(TABLE), Some("table columns"));
    edit(&mut a, Op::RemoveColumn { table: TABLE, column: col(0) });
    let changes = b.import(&a.export_since(&b.version()).unwrap()).unwrap();
    assert!(changes.rows.contains(&TABLE));
    assert_eq!(ids(&b), vec![col(1), col(2)]);
    assert_eq!(text(&b, key(1, 2)), "1.2");
    assert_fresh(&b, &limits);
}

#[test]
fn cells_past_the_table_limit_are_held_back_until_room_is_made() {
    let limits = Limits { table_cells: 4, ..Limits::DEFAULT };
    let a = store_with(1, 3, 2);
    let mut b = open(&a, 2, &limits);
    let t = table(&b);
    assert_eq!(t.filled(), 4);
    assert!(t.held_back(key(2, 0)) && t.held_back(key(2, 1)));
    assert_eq!(text(&b, key(2, 0)), "");
    assert_eq!(b.snapshot().over_limit(TABLE), Some("table cells"));
    // A held-back cell takes no edit.
    assert!(b.apply(&tx(vec![write(key(2, 0), 0..0, "x")]), None).is_err());
    let changes = edit(&mut b, write(key(0, 0), 0..3, ""));
    assert!(changes.cells.iter().any(|(id, cell, _)| *id == TABLE && *cell == key(2, 0)));
    let t = table(&b);
    assert!(!t.held_back(key(2, 0)) && t.held_back(key(2, 1)));
    assert_eq!(text(&b, key(2, 0)), "2.0");
    assert_fresh(&b, &limits);
}

/// A store with two tables of `rows` by 2, `TABLE` first, then `SECOND`.
const SECOND: BlockId = BlockId(12);

fn two_tables(rows: u128) -> Store {
    let mut store = store_with(1, rows, 2);
    let mut draft = TableDraft::new(
        (0..rows).map(|r| row(50 + r)).collect(),
        (0..2).map(|c| Column::new(col(50 + c))).collect(),
    );
    for r in 0..rows {
        for c in 0..2 {
            let text = InlineText::plain(&format!("b{r}.{c}"));
            draft = draft.cell(CellKey::new(row(50 + r), col(50 + c)), text);
        }
    }
    let block = BlockDraft::new(SECOND, "table").table(draft);
    edit(&mut store, Op::InsertBlock { parent: None, index: 2, block });
    store
}

fn second(store: &Store) -> Table {
    store.snapshot().get(SECOND).and_then(|block| block.content.table().cloned()).unwrap()
}

#[test]
fn a_remote_clear_in_one_table_releases_a_held_back_cell_in_another() {
    let limits = Limits { document_cells: 6, ..Limits::DEFAULT };
    let mut a = two_tables(2);
    let mut b = open(&a, 2, &limits);
    let late = CellKey::new(row(51), col(50));
    assert_eq!(b.snapshot().filled_cells(), 6);
    assert!(second(&b).held_back(late));
    assert!(second(&b).held_back(CellKey::new(row(51), col(51))));
    assert_eq!(b.snapshot().over_limit(SECOND), Some("table cells"));
    assert_eq!(b.snapshot().over_limit(TABLE), None);
    // Typing into a filled cell changes no count, and works nothing out.
    let passes = b.cell_passes();
    edit(&mut a, write(key(1, 1), 0..0, "x"));
    b.import(&a.export_since(&b.version()).unwrap()).unwrap();
    assert_eq!(b.cell_passes(), passes);
    edit(&mut a, write(key(0, 1), 0..3, ""));
    let changes = b.import(&a.export_since(&b.version()).unwrap()).unwrap();
    assert!(changes.changed.contains(&SECOND));
    assert!(!second(&b).held_back(late));
    assert_eq!(second(&b).cell(late).map(|t| t.text().to_owned()), Some("b1.0".into()));
    assert!(second(&b).held_back(CellKey::new(row(51), col(51))));
    assert_eq!(b.cell_passes(), passes + 1);
    assert_fresh(&b, &limits);
    // Filling the cell again holds the later one back again.
    edit(&mut a, write(key(0, 1), 0..0, "again"));
    b.import(&a.export_since(&b.version()).unwrap()).unwrap();
    assert!(second(&b).held_back(late));
    assert_fresh(&b, &limits);
}

#[test]
fn under_the_limits_nothing_is_worked_out() {
    let mut a = two_tables(2);
    let mut b = replica_of(&a, 2);
    for _ in 0..3 {
        edit(&mut a, write(key(0, 1), 0..3, ""));
        b.import(&a.export_since(&b.version()).unwrap()).unwrap();
        edit(&mut a, write(key(0, 1), 0..0, "0.1"));
        b.import(&a.export_since(&b.version()).unwrap()).unwrap();
    }
    assert_eq!(text(&b, key(0, 1)), "0.1");
    assert_eq!(b.cell_passes(), 0);
}

/// A table of 3 by 4 whose last row holds one filled cell.
fn nine_cells(replica: u64, limits: &Limits) -> Store {
    let mut store = Store::with_limits(registry(), replica, limits.clone());
    let mut draft =
        TableDraft::new((0..3).map(row).collect(), (0..4).map(|c| Column::new(col(c))).collect());
    for (r, c) in (0..2).flat_map(|r| (0..4).map(move |c| (r, c))).chain([(2, 0)]) {
        draft = draft.cell(key(r, c), InlineText::plain(&format!("{r}.{c}")));
    }
    let block = BlockDraft::new(TABLE, "table").table(draft);
    edit(&mut store, Op::InsertBlock { parent: None, index: 0, block });
    store
}

#[test]
fn two_replicas_each_make_a_first_edit_at_one_cell_object_short_of_the_limit() {
    let limits = Limits { table_cell_objects: 10, ..Limits::DEFAULT };
    let mut a = nine_cells(1, &limits);
    let mut b =
        Store::open_with_limits(registry(), 2, &a.export_snapshot().unwrap(), limits.clone())
            .unwrap();
    assert_eq!(b.snapshot().over_limit(TABLE), None);
    edit(&mut a, write(key(2, 1), 0..0, "a"));
    edit(&mut b, write(key(2, 2), 0..0, "b"));
    assert_eq!(a.snapshot().over_limit(TABLE), Some("table cells"));
    sync(&mut a, &mut b);
    for store in [&mut a, &mut b] {
        assert_eq!(text(store, key(2, 1)), "a");
        assert_eq!(text(store, key(2, 2)), "b");
        assert_eq!(store.snapshot().over_limit(TABLE), Some("table cells"));
        let version = store.version();
        let refused = store.apply(&tx(vec![write(key(2, 3), 0..0, "c")]), None);
        assert!(matches!(
            refused,
            Err(editor_store::StoreError::Model(ModelError::Limit("table cell objects")))
        ));
        assert_eq!(store.version(), version, "a refused first edit writes nothing");
        // A filled cell is edited as usual.
        edit(store, write(key(0, 0), 0..0, "+"));
        assert_fresh(store, &limits);
    }
}

#[test]
fn cells_of_removed_rows_keep_counting_toward_the_cell_objects() {
    let limits = Limits { table_cell_objects: 10, ..Limits::DEFAULT };
    let mut store = nine_cells(1, &limits);
    edit(&mut store, Op::RemoveRow { table: TABLE, row: row(0) });
    assert_eq!(table(&store).filled(), 5);
    edit(&mut store, write(key(2, 1), 0..0, "x"));
    assert!(store.apply(&tx(vec![write(key(2, 2), 0..0, "y")]), None).is_err());
}

#[test]
fn a_table_past_twice_the_cell_objects_is_left_out() {
    let limits = Limits { table_cell_objects: 3, ..Limits::DEFAULT };
    let mut a = store_with(1, 2, 2);
    let mut b = open(&a, 2, &limits);
    assert_eq!(b.snapshot().over_limit(TABLE), Some("table cells"));
    let more = Op::InsertRow { table: TABLE, index: 2, row: row(2) };
    edit(&mut a, more);
    edit(&mut a, write(key(2, 0), 0..0, "x"));
    edit(&mut a, write(key(2, 1), 0..0, "y"));
    b.import(&a.export_since(&b.version()).unwrap()).unwrap();
    assert!(b.snapshot().contains(TABLE), "six cell objects are read, twice the limit");
    edit(&mut a, Op::InsertRow { table: TABLE, index: 3, row: row(3) });
    edit(&mut a, write(key(3, 0), 0..0, "z"));
    edit(&mut a, write(key(3, 1), 0..0, "w"));
    b.import(&a.export_since(&b.version()).unwrap()).unwrap();
    assert!(!b.snapshot().contains(TABLE), "eight are not");
    assert!(b.snapshot().contains(BlockId(11)));
    assert_fresh(&b, &limits);
    // Changes to it from elsewhere cost no full read.
    let reads = b.full_reads();
    edit(&mut a, write(key(0, 0), 0..0, "more"));
    b.import(&a.export_since(&b.version()).unwrap()).unwrap();
    assert_eq!(b.full_reads(), reads);
}

#[test]
fn a_cell_past_its_limits_is_held_as_it_is_and_past_four_times_held_back() {
    let limits = Limits { cell_text_bytes: 4, ..Limits::DEFAULT };
    let mut a = store_with(1, 2, 2);
    edit(&mut a, write(key(0, 0), 0..0, "long "));
    edit(&mut a, write(key(1, 1), 0..0, "much longer than sixteen"));
    let mut b = open(&a, 2, &limits);
    assert_eq!(text(&b, key(0, 0)), "long 0.0");
    assert!(table(&b).held_back(key(1, 1)));
    assert_eq!(b.snapshot().over_limit(TABLE), Some("table cells"));
    // Cut down, not grown.
    assert!(b.apply(&tx(vec![write(key(0, 0), 0..0, "x")]), None).is_err());
    edit(&mut b, write(key(0, 0), 0..5, ""));
    assert_eq!(b.snapshot().over_limit(TABLE), Some("table cells"));
    edit(&mut a, write(key(1, 1), 0..24, ""));
    b.import(&a.export_since(&b.version()).unwrap()).unwrap();
    assert_eq!(text(&b, key(1, 1)), "1.1");
    assert_eq!(b.snapshot().over_limit(TABLE), None);
    assert_fresh(&b, &limits);
}

#[test]
fn a_document_at_its_cell_limits_opens_without_working_anything_out() {
    let a = two_tables(2);
    let at = Limits { table_cells: 4, document_cells: 8, ..Limits::DEFAULT };
    let b = open(&a, 2, &at);
    assert_eq!(b.snapshot().filled_cells(), 8);
    assert_eq!(b.cell_passes(), 0);
    let past = Limits { document_cells: 7, ..at };
    let c = open(&a, 3, &past);
    assert_eq!(c.snapshot().filled_cells(), 7);
    assert_eq!(c.cell_passes(), 1);
}
