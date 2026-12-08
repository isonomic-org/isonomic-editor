// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Undo, redo and imports are followed block by block, and a refused
//! transaction leaves no trace.

mod common;

use common::*;
use editor_model::*;
use editor_store::Store;

fn assert_same(one: &Store, two: &Store) {
    let (x, y) = (one.snapshot(), two.snapshot());
    assert_eq!(x.flat(), y.flat());
    for id in x.flat() {
        assert_eq!(x.get(id), y.get(id), "block {id}");
        assert_eq!(x.parent(id), y.parent(id));
    }
}

#[test]
fn structural_undo_redo_and_import_read_only_what_changed() {
    let mut one = Store::new(registry(), 1);
    let a = add(&mut one, None, 0, "a");
    let b = add(&mut one, None, 1, "b");
    let c = add(&mut one, Some(a), 0, "c");
    let d = add(&mut one, Some(c), 0, "d");
    let mut two = Store::open(registry(), 2, &one.export_snapshot().unwrap()).unwrap();
    let base = (one.full_reads(), two.full_reads());

    // An insertion.
    let e = add(&mut one, Some(a), 1, "e");
    let undone = one.undo().unwrap();
    assert_eq!(undone.changes.removed, [e]);
    assert!(!one.snapshot().contains(e));
    let redone = one.redo().unwrap();
    assert_eq!(redone.changes.added, [e]);
    assert_eq!(one.snapshot().children(Some(a)), [c, e]);
    assert_eq!(text(&one, e), "e");
    assert_matches_bytes(&one);

    // A move, with a text edit in the same step.
    let step = tx(vec![Op::MoveBlock { id: c, parent: None, index: 2 }, replace(b, 1..1, "!")]);
    one.apply(&step, None).unwrap();
    let undone = one.undo().unwrap();
    assert_eq!(undone.changes.moved, [c]);
    assert_eq!(undone.changes.changed, [b]);
    assert_eq!(one.snapshot().parent(c), Some(a));
    assert_eq!(text(&one, b), "b");
    one.redo().unwrap();
    assert_eq!(one.snapshot().root(), [a, b, c]);
    assert_eq!(one.snapshot().children(Some(c)), [d]);
    assert_matches_bytes(&one);

    // A removal that takes blocks under it along.
    one.apply(&tx(vec![Op::RemoveBlock { id: c }]), None).unwrap();
    let undone = one.undo().unwrap();
    let mut added = undone.changes.added.clone();
    added.sort();
    assert_eq!(added, [c, d]);
    assert_eq!(one.snapshot().children(Some(c)), [d]);
    assert_eq!(text(&one, d), "d");
    one.redo().unwrap();
    assert!(!one.snapshot().contains(c) && !one.snapshot().contains(d));
    one.undo().unwrap();
    assert_matches_bytes(&one);

    // The other replica follows all of it, then a second round.
    let changes = two.import(&one.export_since(&two.version()).unwrap()).unwrap();
    assert!(changes.added.contains(&e) && changes.moved.contains(&c));
    assert_same(&one, &two);
    one.apply(
        &tx(vec![Op::RemoveBlock { id: a }, Op::MoveBlock { id: d, parent: None, index: 0 }]),
        None,
    )
    .unwrap();
    add(&mut two, Some(b), 0, "under b");
    sync(&mut one, &mut two);
    assert_same(&one, &two);
    assert_matches_bytes(&one);
    assert_matches_bytes(&two);
    // Edits keep working on blocks that came in block by block.
    two.apply(&tx(vec![replace(d, 1..1, "+")]), None).unwrap();
    sync(&mut one, &mut two);
    assert_eq!(text(&one, d), "d+");

    assert_eq!((one.full_reads(), two.full_reads()), base, "no whole-document read was needed");
}

#[test]
fn concurrent_moves_into_each_other_are_followed() {
    let mut one = Store::new(registry(), 1);
    let a = add(&mut one, None, 0, "a");
    let b = add(&mut one, None, 1, "b");
    let mut two = Store::open(registry(), 2, &one.export_snapshot().unwrap()).unwrap();
    one.apply(&tx(vec![Op::MoveBlock { id: b, parent: Some(a), index: 0 }]), None).unwrap();
    two.apply(&tx(vec![Op::MoveBlock { id: a, parent: Some(b), index: 0 }]), None).unwrap();
    sync(&mut one, &mut two);
    assert_same(&one, &two);
    assert_eq!(one.snapshot().len(), 2);
    assert_matches_bytes(&one);
    assert_matches_bytes(&two);
}

#[test]
fn a_refused_transaction_leaves_nothing_for_other_replicas() {
    let mut one = Store::new(registry(), 1);
    let a = add(&mut one, None, 0, "alpha");
    let mut two = Store::open(registry(), 2, &one.export_snapshot().unwrap()).unwrap();
    let (version, bytes) = (one.version(), one.export_snapshot().unwrap());

    let extra = one.ids().next_id();
    let bad = tx(vec![
        replace(a, 5..5, "!"),
        Op::InsertBlock { parent: None, index: 1, block: para(extra, "new") },
        Op::RemoveBlock { id: BlockId(42) },
    ]);
    assert!(one.apply(&bad, None).is_err());
    assert_eq!(one.version(), version, "the history did not grow");
    assert_eq!(one.export_snapshot().unwrap(), bytes);
    assert!(two.import(&one.export_since(&two.version()).unwrap()).unwrap().is_empty());
    assert_eq!(two.snapshot().len(), 1);
    assert!(!one.can_redo());

    // The one undo step is still the block's insertion.
    assert!(one.undo().is_some());
    assert!(one.snapshot().is_empty() && !one.can_undo());
    one.redo().unwrap();
    assert_eq!(text(&one, a), "alpha");
}

#[test]
fn a_refused_repair_refuses_the_whole_transaction() {
    let mut one = Store::new(registry(), 1);
    let a = add(&mut one, None, 0, "alpha");
    one.set_normalizer(Box::new(|_, _, _| vec![Op::RemoveBlock { id: BlockId(42) }]));
    let version = one.version();
    assert!(one.apply(&tx(vec![replace(a, 0..0, "x")]), None).is_err());
    assert_eq!(one.version(), version);
    assert_eq!(text(&one, a), "alpha");
}

#[test]
fn the_same_import_reports_its_changes_in_the_same_order() {
    let run = || {
        let mut one = Store::new(registry(), 1);
        let ids: Vec<BlockId> = (0..24).map(|at| add(&mut one, None, at, "text")).collect();
        let mut two = Store::open(registry(), 2, &one.export_snapshot().unwrap()).unwrap();
        let mut ops: Vec<Op> = ids.iter().rev().map(|id| replace(*id, 0..0, "+")).collect();
        for (at, id) in ids.iter().enumerate().skip(1).step_by(3) {
            ops.push(Op::MoveBlock { id: *id, parent: Some(ids[at - 1]), index: 0 });
        }
        one.apply(&tx(ops), None).unwrap();
        let imported = two.import(&one.export_since(&two.version()).unwrap()).unwrap();
        (imported, one.undo().unwrap().changes, one.redo().unwrap().changes)
    };
    let first = run();
    for _ in 0..8 {
        assert_eq!(run(), first);
    }
}

#[test]
fn repairs_refused_after_an_import_are_reported_and_tried_again() {
    let mut one = Store::new(registry(), 1);
    let a = add(&mut one, None, 0, "alpha");
    let mut two = Store::open(registry(), 2, &one.export_snapshot().unwrap()).unwrap();
    assert!(two.repair_error().is_none());

    // A repair the model refuses: the import is taken in, nothing is
    // written for the repair, and the refusal can be read.
    two.set_normalizer(Box::new(|_, _, _| vec![Op::RemoveBlock { id: BlockId(42) }]));
    one.apply(&tx(vec![replace(a, 5..5, "!")]), None).unwrap();
    let changes = two.import(&one.export_since(&two.version()).unwrap()).unwrap();
    assert_eq!(changes.changed, [a]);
    assert_eq!(text(&two, a), "alpha!");
    assert!(two.repair_error().is_some());
    assert_eq!(two.version(), one.version(), "no repair was written");
    assert_matches_bytes(&two);

    // The next import calls for repairs again; these are made.
    two.set_normalizer(Box::new(|doc, _, _| {
        let id = doc.flat()[0];
        let done = doc.get(id).is_some_and(|block| block.content.text().starts_with('#'));
        if done { Vec::new() } else { vec![replace(id, 0..0, "#")] }
    }));
    one.apply(&tx(vec![replace(a, 6..6, "?")]), None).unwrap();
    two.import(&one.export_since(&two.version()).unwrap()).unwrap();
    assert!(two.repair_error().is_none());
    assert_eq!(text(&two, a), "#alpha!?");
    assert_matches_bytes(&two);
    assert!(!two.can_undo(), "repairs are not this replica's undo steps");
}

#[test]
fn a_block_added_and_moved_in_one_change_is_reported_as_added_only() {
    let mut one = Store::new(registry(), 1);
    let a = add(&mut one, None, 0, "a");
    let b = add(&mut one, None, 1, "b");
    let mut two = Store::open(registry(), 2, &one.export_snapshot().unwrap()).unwrap();
    let (x, y) = (one.ids().next_id(), one.ids().next_id());
    let ops = vec![
        Op::InsertBlock { parent: None, index: 2, block: para(x, "x") },
        Op::MoveBlock { id: b, parent: None, index: 0 },
        Op::InsertBlock { parent: Some(a), index: 0, block: para(y, "y") },
        Op::MoveBlock { id: y, parent: None, index: 1 },
    ];
    let local = one.apply(&tx(ops), None).unwrap();
    let imported = two.import(&one.export_since(&two.version()).unwrap()).unwrap();
    one.undo().unwrap();
    let redone = one.redo().unwrap().changes;
    for changes in [&local, &imported, &redone] {
        let mut added = changes.added.clone();
        added.sort();
        assert_eq!(added, [x, y]);
        assert!(!changes.moved.contains(&x) && !changes.moved.contains(&y), "{changes:?}");
    }
    assert_matches_bytes(&two);
    assert_matches_bytes(&one);
}
