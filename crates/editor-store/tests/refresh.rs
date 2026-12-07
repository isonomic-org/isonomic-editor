// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Undo, redo and imports are followed block by block, a refused
//! transaction leaves no trace, and limits hold on every path.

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
fn remote_text_past_a_limit_degrades() {
    let mut big = Store::new(registry(), 1);
    let a = add(&mut big, None, 0, "short");
    let b = add(&mut big, None, 1, "keeper");
    let limits = Limits { text_bytes: 16, runs: 4, props: 2, ..Limits::default() };
    let mut small = Store::with_limits(registry(), 2, limits);
    small.import(&big.export_snapshot().unwrap()).unwrap();
    assert_eq!(small.snapshot().len(), 2);

    // Text that grows past the limit, as a text-only change.
    big.apply(&tx(vec![replace(a, 5..5, &"x".repeat(40))]), None).unwrap();
    small.import(&big.export_since(&small.version()).unwrap()).unwrap();
    let doc = small.snapshot();
    // The change is refused: the block stays where it was, with the
    // text it had.
    assert_eq!(doc.flat(), vec![a, b]);
    assert_eq!(doc.get(a).unwrap().content.text(), "short");
    assert_eq!(doc.get(b).unwrap().content.text(), "keeper");
    let reads = small.full_reads();

    // Too many runs of marks, and too many properties.
    let marks = (0..6).map(|at| Op::AddMark { id: b, range: at..at + 1, mark: Mark::Bold });
    let marks: Vec<Op> = marks.step_by(2).collect();
    big.apply(&tx(marks), None).unwrap();
    let props = (0..5).map(|at| Op::SetProp {
        id: b,
        key: format!("k{at}"),
        value: Some(PropValue::Int(at)),
    });
    big.apply(&tx(props.collect()), None).unwrap();
    small.import(&big.export_since(&small.version()).unwrap()).unwrap();
    let doc = small.snapshot();
    for id in doc.flat() {
        let block = doc.get(id).unwrap();
        assert!(block.content.text().len() <= 16 && block.props.len() <= 2);
        if let Content::Inline(inline) = &block.content {
            assert!(inline.runs().len() <= 4);
        }
    }

    // The replica still takes later changes and still edits.
    let c = add(&mut big, None, 2, "after");
    small.import(&big.export_since(&small.version()).unwrap()).unwrap();
    assert_eq!(text(&small, c), "after");
    assert_eq!(small.full_reads(), reads, "a refused change costs no whole-document read");
    small.apply(&tx(vec![replace(c, 5..5, "!")]), None).unwrap();
    assert_eq!(text(&small, c), "after!");
}
