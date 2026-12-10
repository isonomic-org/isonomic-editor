// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What is left out or held back follows order (B35): a row inserted
//! elsewhere pushes the last one out, moving a table changes which of
//! its cells count first, undo brings back what was there, and an atom
//! attribute nested too deep in a cell is left out alone.

use editor_model::*;
use editor_store::Store;

use crate::support::*;

fn open(store: &Store, replica: u64, limits: &Limits) -> Store {
    let bytes = store.export_snapshot().unwrap();
    Store::open_with_limits(registry(), replica, &bytes, limits.clone()).unwrap()
}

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

fn import(from: &Store, to: &mut Store) -> Changes {
    to.import(&from.export_since(&to.version()).unwrap()).unwrap()
}

#[test]
fn a_row_inserted_elsewhere_pushes_the_last_one_out_and_undo_brings_it_back() {
    let limits = Limits { table_rows: 3, ..Limits::DEFAULT };
    let mut a = store_with(1, 3, 2);
    let mut b = open(&a, 2, &limits);
    assert_eq!(b.snapshot().over_limit(TABLE), None);
    edit(&mut a, Op::InsertRow { table: TABLE, index: 0, row: row(7) });
    edit(&mut a, write(CellKey::new(row(7), col(0)), 0..0, "new"));
    import(&a, &mut b);
    assert_eq!(table(&b).rows(), &[row(7), row(0), row(1)]);
    assert_eq!(text(&b, key(2, 0)), "");
    assert_eq!(text(&b, CellKey::new(row(7), col(0))), "new");
    assert_eq!(b.snapshot().over_limit(TABLE), Some("table rows"));
    assert_fresh(&b, &limits);
    // Removing a row here lets the last one in; undoing puts it out.
    edit(&mut b, Op::RemoveRow { table: TABLE, row: row(0) });
    assert_eq!(table(&b).rows(), &[row(7), row(1), row(2)]);
    assert_eq!(text(&b, key(2, 0)), "2.0");
    assert_eq!(b.snapshot().over_limit(TABLE), None);
    b.undo().unwrap();
    assert_eq!(table(&b).rows(), &[row(7), row(0), row(1)]);
    assert_eq!(b.snapshot().over_limit(TABLE), Some("table rows"));
    assert_fresh(&b, &limits);
}

const SECOND: BlockId = BlockId(12);

/// `TABLE`, a paragraph, then a second table of one row of two cells.
fn two_tables() -> Store {
    let mut store = store_with(1, 1, 2);
    let mut draft =
        TableDraft::new(vec![row(50)], vec![Column::new(col(50)), Column::new(col(51))]);
    for c in 0..2 {
        draft = draft.cell(CellKey::new(row(50), col(50 + c)), InlineText::plain("b"));
    }
    let block = BlockDraft::new(SECOND, "table").table(draft);
    edit(&mut store, Op::InsertBlock { parent: None, index: 2, block });
    store
}

fn held(store: &Store, id: BlockId) -> usize {
    let snapshot = store.snapshot();
    let table = snapshot.get(id).and_then(|block| block.content.table()).unwrap();
    let keys =
        table.rows().iter().flat_map(|r| table.columns().iter().map(|c| CellKey::new(*r, c.id)));
    keys.filter(|key| table.held_back(*key)).count()
}

#[test]
fn moving_a_table_changes_which_cells_count_first() {
    let limits = Limits { document_cells: 3, ..Limits::DEFAULT };
    let a = two_tables();
    let mut b = open(&a, 2, &limits);
    assert_eq!((held(&b, TABLE), held(&b, SECOND)), (0, 1));
    edit(&mut b, Op::MoveBlock { id: SECOND, parent: None, index: 0 });
    assert_eq!((held(&b, TABLE), held(&b, SECOND)), (1, 0));
    assert_fresh(&b, &limits);
    // Removing the first table lets every cell of the other in.
    edit(&mut b, Op::RemoveBlock { id: SECOND });
    assert_eq!(held(&b, TABLE), 0);
    assert_eq!(b.snapshot().over_limit(TABLE), None);
    b.undo().unwrap();
    assert_eq!((held(&b, TABLE), held(&b, SECOND)), (1, 0));
    assert_fresh(&b, &limits);
}

/// Lists nested `levels` deep, around a number.
fn deep(levels: usize) -> PropValue {
    (0..levels).fold(PropValue::Int(1), |value, _| PropValue::List(vec![value]))
}

#[test]
fn an_atom_attribute_nested_too_deep_in_a_cell_is_left_out_alone() {
    let limits = Limits { cell_value_depth: 4, ..Limits::DEFAULT };
    let mut a = store_with(1, 1, 1);
    let attrs = Props::from([("deep".to_owned(), deep(8)), ("n".to_owned(), 1.into())]);
    let atom = InlineText::atom(Atom { kind: "mention".into(), attrs }, Marks::default());
    edit(&mut a, Op::ReplaceCellText { table: TABLE, cell: key(0, 0), range: 0..0, with: atom });
    let b = open(&a, 2, &limits);
    let t = table(&b);
    let cell = t.cell(key(0, 0)).unwrap();
    assert!(cell.text().ends_with("0.0"));
    let kept = cell.runs().iter().find_map(|run| run.atom.clone()).unwrap().attrs;
    assert_eq!(kept.keys().collect::<Vec<_>>(), ["n"]);
    assert_eq!(b.snapshot().over_limit(TABLE), Some("table cells"));
    assert_fresh(&b, &limits);
}
