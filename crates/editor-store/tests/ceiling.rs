// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A block another replica or loaded bytes took past the ceiling on
//! what a block may hold is left out of the snapshot, with what is
//! under it, and stays in the replica. Every block the snapshot has is
//! held as the replica holds it, so offsets never differ.

mod common;

use common::*;
use editor_model::*;
use editor_store::{Store, StoreError};

/// Content limits of 16 bytes, 4 runs and 2 properties; the ceiling is
/// four times those: 64 bytes, 16 runs and 8 properties.
const LIMITS: Limits = Limits {
    blocks: 50_000,
    depth: 32,
    text_bytes: 16,
    runs: 4,
    props: 2,
    paste_bytes: 16 << 20,
    ceiling: 4,
    value_depth: 64,
};

/// What a fresh replica with the same limits reads from the bytes.
fn assert_as_loaded(store: &Store) {
    let mut fresh = Store::with_limits(registry(), 99, LIMITS);
    fresh.import(&store.export_snapshot().unwrap()).unwrap();
    let (a, b) = (store.snapshot(), fresh.snapshot());
    assert_eq!(a.flat(), b.flat());
    for id in a.flat() {
        assert_eq!(a.get(id), b.get(id), "block {id}");
        assert_eq!(a.parent(id), b.parent(id));
    }
}

/// Blocks `a` (with a child `c`) and `b` on a large replica and a small
/// one; `a` is taken to 45 bytes, past the limit and under the ceiling.
fn trio() -> (Store, Store, [BlockId; 3]) {
    let mut big = Store::new(registry(), 1);
    let a = add(&mut big, None, 0, "short");
    let b = add(&mut big, None, 1, "keeper");
    let c = add(&mut big, Some(a), 0, "child");
    let mut small = Store::with_limits(registry(), 2, LIMITS);
    small.import(&big.export_snapshot().unwrap()).unwrap();
    big.apply(&tx(vec![replace(a, 5..5, &"x".repeat(40))]), None).unwrap();
    small.import(&big.export_since(&small.version()).unwrap()).unwrap();
    assert_eq!(small.snapshot().over_limit(a), Some("text per block"));
    (big, small, [a, b, c])
}

fn push(from: &Store, to: &mut Store) -> Changes {
    to.import(&from.export_since(&to.version()).unwrap()).unwrap()
}

#[test]
fn a_remote_block_past_the_ceiling_is_left_out_and_comes_back_whole() {
    let (mut big, mut small, [a, b, c]) = trio();
    big.apply(&tx(vec![replace(a, 45..45, &"y".repeat(20))]), None).unwrap();
    let changes = push(&big, &mut small);
    assert_eq!(changes.removed.len(), 2);
    assert!(changes.removed.contains(&a) && changes.removed.contains(&c));
    assert_eq!(small.snapshot().flat(), [b]);
    assert_as_loaded(&small);
    // The other replica typing in it, or in its child, needs no full
    // read here.
    let reads = small.full_reads();
    big.apply(&tx(vec![replace(a, 0..0, "+")]), None).unwrap();
    assert_eq!(push(&big, &mut small), Changes::default());
    big.apply(&tx(vec![replace(c, 0..0, "+")]), None).unwrap();
    assert_eq!(push(&big, &mut small), Changes::default());
    assert_eq!(small.full_reads(), reads);
    big.apply(&tx(vec![replace(a, 0..1, ""), replace(c, 0..1, "")]), None).unwrap();
    push(&big, &mut small);

    // Typing in the left-out block is refused, leaving nothing behind;
    // typing elsewhere lands where it was made, on both replicas.
    let version = small.version();
    assert!(small.apply(&tx(vec![replace(a, 0..0, "!")]), None).is_err());
    assert!(small.apply(&tx(vec![replace(c, 0..0, "!")]), None).is_err());
    assert_eq!(small.version(), version);
    small.apply(&tx(vec![replace(b, 3..3, "-")]), None).unwrap();
    assert_eq!(text(&small, b), "kee-per");
    sync(&mut big, &mut small);
    assert_eq!(text(&big, b), "kee-per");
    assert_eq!(text(&big, a).len(), 65);

    // Cut back under the ceiling, the block and its child return with
    // exactly what the replica holds.
    big.apply(&tx(vec![replace(a, 10..30, "")]), None).unwrap();
    let changes = push(&big, &mut small);
    assert!(changes.added.contains(&a) && changes.added.contains(&c));
    assert_eq!(small.snapshot().flat(), big.snapshot().flat());
    assert_eq!(small.snapshot().get(a), big.snapshot().get(a));
    assert_eq!(text(&small, c), "child");
    assert_eq!(small.snapshot().over_limit(a), Some("text per block"));
    // Edits that do not grow it land at the same offsets on both.
    small.apply(&tx(vec![replace(a, 44..45, "Z"), replace(a, 0..1, "S")]), None).unwrap();
    sync(&mut big, &mut small);
    assert_eq!(text(&big, a), text(&small, a));
    assert!(text(&small, a).starts_with('S') && text(&small, a).ends_with('Z'));
    assert_as_loaded(&small);
}

#[test]
fn a_new_remote_block_past_the_ceiling_is_never_taken_in() {
    let (mut big, mut small, [_, b, _]) = trio();
    // A new block past the ceiling on property bytes is left out
    // without a full read.
    let reads = small.full_reads();
    let p = big.ids().next_id();
    let block = para(p, "p").prop("k", "v".repeat(64).as_str());
    big.apply(&tx(vec![Op::InsertBlock { parent: None, index: 2, block }]), None).unwrap();
    push(&big, &mut small);
    assert!(!small.snapshot().contains(p));
    assert_eq!(small.full_reads(), reads);
    assert_as_loaded(&small);
    let d = add(&mut big, None, 0, &"w".repeat(65));
    let e = add(&mut big, Some(d), 0, "under");
    let changes = push(&big, &mut small);
    assert!(!changes.added.contains(&d) && !changes.added.contains(&e));
    assert!(!small.snapshot().contains(d) && !small.snapshot().contains(e));
    assert!(small.snapshot().contains(b));
    assert_as_loaded(&small);
    // Edits around it, before and after it in the replica's order.
    let id = small.ids().next_id();
    let block = para(id, "first");
    small.apply(&tx(vec![Op::InsertBlock { parent: None, index: 0, block }]), None).unwrap();
    sync(&mut big, &mut small);
    // Put before the block it was put before here.
    assert_eq!(big.snapshot().root()[..3], [d, id, small.snapshot().root()[1]]);
    assert_as_loaded(&small);
}

#[test]
fn marks_and_properties_past_the_ceiling_leave_the_block_out() {
    let (mut big, mut small, [_, b, _]) = trio();
    let marks = (0..6).map(|at| Op::AddMark { id: b, range: at..at + 1, mark: Mark::Bold });
    let marks: Vec<Op> = marks.step_by(2).collect();
    big.apply(&tx(marks), None).unwrap();
    push(&big, &mut small);
    assert_eq!(small.snapshot().over_limit(b), Some("marks per block"));
    // Twenty runs: past the ceiling of sixteen.
    big.apply(&tx(vec![replace(b, 6..6, "abcdefghijklmn")]), None).unwrap();
    let more =
        (6..20).step_by(2).map(|at| Op::AddMark { id: b, range: at..at + 1, mark: Mark::Bold });
    big.apply(&tx(more.collect()), None).unwrap();
    let held = big.snapshot().get(b).unwrap().content.clone();
    assert!(matches!(&held, Content::Inline(inline) if inline.runs().len() > 16));
    push(&big, &mut small);
    assert!(!small.snapshot().contains(b));
    assert_as_loaded(&small);
    let reads = small.full_reads();
    big.apply(&tx(vec![replace(b, 0..1, "K")]), None).unwrap();
    assert_eq!(push(&big, &mut small), Changes::default());
    assert_eq!(small.full_reads(), reads);

    let f = add(&mut big, None, 0, "props");
    let props = (0..9).map(|at| Op::SetProp {
        id: f,
        key: format!("k{at}"),
        value: Some(PropValue::Bool(at % 2 == 0)),
    });
    big.apply(&tx(props.collect()), None).unwrap();
    push(&big, &mut small);
    assert!(!small.snapshot().contains(f));
    big.apply(&tx(vec![Op::SetProp { id: f, key: "k0".into(), value: None }]), None).unwrap();
    push(&big, &mut small);
    assert_eq!(small.snapshot().over_limit(f), Some("props per block"));
    assert_eq!(small.snapshot().get(f), big.snapshot().get(f));
    assert_as_loaded(&small);
}

#[test]
fn undo_and_redo_around_a_block_that_went_past_the_ceiling() {
    let (mut big, mut small, [a, b, _]) = trio();
    // Edits here: one in `a` that does not grow it, one in `b`.
    small.apply(&tx(vec![replace(a, 0..1, "S")]), None).unwrap();
    small.apply(&tx(vec![replace(b, 0..0, "<")]), None).unwrap();
    sync(&mut big, &mut small);
    big.apply(&tx(vec![replace(a, 45..45, &"y".repeat(20))]), None).unwrap();
    push(&big, &mut small);
    assert!(!small.snapshot().contains(a));

    // Undoing the edit in `b` works; undoing the one in the left-out
    // block changes the replica but not the snapshot, and panics not.
    small.undo().unwrap();
    assert_eq!(text(&small, b), "keeper");
    small.undo().unwrap();
    assert!(!small.snapshot().contains(a));
    assert_as_loaded(&small);
    small.redo().unwrap();
    small.redo().unwrap();
    assert_eq!(text(&small, b), "<keeper");
    assert_as_loaded(&small);

    // Back under the ceiling, the block holds every edit both made.
    big.apply(&tx(vec![replace(a, 30..65, "")]), None).unwrap();
    sync(&mut big, &mut small);
    assert_eq!(small.snapshot().get(a), big.snapshot().get(a));
    assert!(text(&small, a).starts_with("Short"));
    assert_eq!(text(&big, b), "<keeper");
    assert_as_loaded(&small);
}

#[test]
fn loaded_bytes_with_a_block_past_the_ceiling_load_without_it() {
    let (mut big, _, [a, b, c]) = trio();
    big.apply(&tx(vec![replace(a, 0..0, &"y".repeat(20))]), None).unwrap();
    let bytes = big.export_snapshot().unwrap();
    let mut small = Store::with_limits(registry(), 4, LIMITS);
    small.import(&bytes).unwrap();
    assert_eq!(small.snapshot().flat(), [b]);
    assert!(!small.snapshot().contains(c));
    // Structure is still followed after loading.
    let d = add(&mut big, None, 2, "later");
    push(&big, &mut small);
    assert_eq!(small.snapshot().flat(), [b, d]);
    small.apply(&tx(vec![replace(d, 5..5, "!")]), None).unwrap();
    sync(&mut big, &mut small);
    assert_eq!(text(&big, d), "later!");
    assert_as_loaded(&small);

    // The default ceiling, through `Store::open`.
    let limit = Limits::default().held_text_bytes();
    let roomy = Limits { text_bytes: limit + 1, ..Limits::default() };
    let mut huge = Store::with_limits(registry(), 5, roomy);
    let g = add(&mut huge, None, 0, "");
    let h = add(&mut huge, None, 1, "fits");
    huge.apply(&tx(vec![replace(g, 0..0, &"g".repeat(limit + 1))]), None).unwrap();
    let opened = Store::open(registry(), 6, &huge.export_snapshot().unwrap()).unwrap();
    assert_eq!(opened.snapshot().flat(), [h]);
}

#[test]
fn a_left_out_block_whose_type_drops_its_marks_comes_back_as_a_load_has_it() {
    let (big, mut small, [_, b, _]) = trio();
    let marks =
        (0..20).step_by(2).map(|at| Op::AddMark { id: b, range: at..at + 1, mark: Mark::Bold });
    let mut big = big;
    big.apply(&tx(vec![replace(b, 6..6, "abcdefghijklmn")]), None).unwrap();
    big.apply(&tx(marks.collect()), None).unwrap();
    push(&big, &mut small);
    assert!(!small.snapshot().contains(b));
    // Another replica changes only the type, to one without marks,
    // leaving the runs in its text: a code block counts none.
    let doc = loro::LoroDoc::new();
    doc.set_peer_id(77).unwrap();
    doc.import(&big.export_snapshot().unwrap()).unwrap();
    let version = doc.oplog_vv();
    let tree = doc.get_tree("blocks");
    let node = tree.children(loro::TreeParentId::Root).unwrap()[1];
    tree.get_meta(node).unwrap().insert("kind", kinds::CODE).unwrap();
    doc.commit();
    small.import(&doc.export(loro::ExportMode::updates(&version)).unwrap()).unwrap();
    assert!(small.snapshot().contains(b));
    assert_eq!(small.snapshot().get(b).unwrap().kind, BlockKind::new(kinds::CODE));
    assert_as_loaded(&small);
}

#[test]
fn a_property_holding_more_than_the_ceiling_leaves_the_block_out() {
    let (mut big, mut small, [_, b, _]) = trio();
    let set =
        |value: &str| Op::SetProp { id: b, key: "k".into(), value: Some(PropValue::from(value)) };
    // Here a block's properties and tunes may hold 16 bytes; the
    // larger replica may give it more. Taken in, they may hold 64
    // bytes together, not more.
    let refused = small.apply(&tx(vec![set(&"v".repeat(16))]), None);
    assert!(matches!(refused, Err(StoreError::Model(ModelError::Limit("props per block")))));
    big.apply(&tx(vec![set(&"v".repeat(63))]), None).unwrap();
    push(&big, &mut small);
    assert!(small.snapshot().contains(b));
    big.apply(&tx(vec![set(&"v".repeat(64))]), None).unwrap();
    push(&big, &mut small);
    assert!(!small.snapshot().contains(b));
    assert_as_loaded(&small);
    let reads = small.full_reads();
    big.apply(&tx(vec![replace(b, 0..1, "K")]), None).unwrap();
    push(&big, &mut small);
    assert_eq!(small.full_reads(), reads);
    big.apply(&tx(vec![set("small")]), None).unwrap();
    push(&big, &mut small);
    assert_eq!(small.snapshot().get(b), big.snapshot().get(b));
}

#[test]
fn a_local_edit_never_takes_property_bytes_past_the_limit() {
    let mut one = Store::with_limits(registry(), 1, LIMITS);
    let mut two = Store::with_limits(registry(), 2, LIMITS);
    let b = add(&mut one, None, 0, "block");
    let value = |len: usize| Some(PropValue::from("v".repeat(len).as_str()));
    let prop = |len| Op::SetProp { id: b, key: "k".into(), value: value(len) };
    let tune = |len| Op::SetTune { id: b, key: "t".into(), value: value(len) };
    // "k" and 15 bytes take all 16; a tune on top is one byte too many.
    one.apply(&tx(vec![prop(15)]), None).unwrap();
    let version = one.version();
    assert!(one.apply(&tx(vec![tune(0)]), None).is_err());
    assert!(one.apply(&tx(vec![prop(16)]), None).is_err());
    assert!(one.apply(&tx(vec![prop(4), tune(64)]), None).is_err());
    assert_eq!(one.version(), version);
    assert_eq!(one.snapshot().over_limit(b), None);
    // A smaller value makes room again.
    one.apply(&tx(vec![prop(4), tune(9)]), None).unwrap();
    sync(&mut one, &mut two);
    assert_eq!(two.snapshot().get(b), one.snapshot().get(b));
    assert_as_loaded(&one);
    assert_as_loaded(&two);

    // With the default limits the same holds at a mebibyte, so no
    // replica can make a block that a load of its own bytes leaves out.
    let mut big = Store::new(registry(), 3);
    let c = add(&mut big, None, 0, "block");
    let at = |len: usize| Op::SetProp { id: c, key: "k".into(), value: value(len) };
    let limit = Limits::default().text_bytes;
    assert!(big.apply(&tx(vec![at(limit)]), None).is_err());
    big.apply(&tx(vec![at(limit - 1)]), None).unwrap();
    let mut fresh = Store::new(registry(), 4);
    fresh.import(&big.export_snapshot().unwrap()).unwrap();
    assert_eq!(fresh.snapshot().get(c), big.snapshot().get(c));
}
