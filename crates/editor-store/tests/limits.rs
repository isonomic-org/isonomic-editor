// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A block another replica took past a content limit is held as the
//! replica holds it: the snapshot and the replica never differ, edits
//! land where they were made, and only growth is refused.

mod common;

use common::*;
use editor_model::*;
use editor_store::Store;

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

/// A large replica and a small one, with one block `short`, and the
/// block taken to 45 bytes by the large one.
fn pair() -> (Store, Store, BlockId) {
    let mut big = Store::new(registry(), 1);
    let a = add(&mut big, None, 0, "short");
    add(&mut big, None, 1, "keeper");
    let mut small = Store::with_limits(registry(), 2, LIMITS);
    small.import(&big.export_snapshot().unwrap()).unwrap();
    big.apply(&tx(vec![replace(a, 5..5, &"x".repeat(40))]), None).unwrap();
    let changes = small.import(&big.export_since(&small.version()).unwrap()).unwrap();
    assert_eq!(changes.changed, [a]);
    (big, small, a)
}

/// The small replica's snapshot is what its bytes hold and what the
/// large replica has after a sync.
fn assert_in_line(big: &mut Store, small: &mut Store) {
    sync(big, small);
    assert_matches_bytes(small);
    let (x, y) = (big.snapshot(), small.snapshot());
    assert_eq!(x.flat(), y.flat());
    for id in x.flat() {
        assert_eq!(x.get(id), y.get(id), "block {id}");
    }
}

#[test]
fn remote_text_past_the_limit_is_held_as_the_replica_holds_it() {
    let (mut big, mut small, a) = pair();
    let long = format!("short{}", "x".repeat(40));
    assert_eq!(text(&small, a), long);
    assert_eq!(small.snapshot().over_limit(a), Some("text per block"));
    assert_eq!(small.snapshot().flat().len(), 2);
    assert_in_line(&mut big, &mut small);
}

#[test]
fn typing_in_a_block_past_the_limit_is_refused_and_leaves_no_trace() {
    let (mut big, mut small, a) = pair();
    let long = text(&small, a);
    let version = small.version();
    for at in [0, 3, 5, 20, 45] {
        assert!(small.apply(&tx(vec![replace(a, at..at, "!")]), None).is_err(), "at {at}");
        assert_eq!(text(&small, a), long);
    }
    // Replacing with more than is taken out grows the block too.
    assert!(small.apply(&tx(vec![replace(a, 2..3, "ab")]), None).is_err());
    assert_eq!(small.version(), version);
    assert!(!small.can_undo());
    assert_in_line(&mut big, &mut small);
}

#[test]
fn edits_that_do_not_grow_the_block_land_where_they_were_made() {
    let (mut big, mut small, a) = pair();
    // Same length, at the start, in the middle and at the end.
    small.apply(&tx(vec![replace(a, 0..1, "S")]), None).unwrap();
    small.apply(&tx(vec![replace(a, 20..21, "Y")]), None).unwrap();
    small.apply(&tx(vec![replace(a, 44..45, "Z")]), None).unwrap();
    let edited = format!("Short{}Y{}Z", "x".repeat(15), "x".repeat(23));
    assert_eq!(text(&small, a), edited);
    assert_eq!(small.snapshot().over_limit(a), Some("text per block"));
    assert_in_line(&mut big, &mut small);
    assert_eq!(text(&big, a), edited);

    // Deleting, in the middle and at the end, down to under the limit.
    small.apply(&tx(vec![replace(a, 5..20, "")]), None).unwrap();
    assert_eq!(text(&small, a), format!("ShortY{}Z", "x".repeat(23)));
    small.apply(&tx(vec![replace(a, 6..30, "")]), None).unwrap();
    assert_eq!(text(&small, a), "ShortY");
    assert_eq!(small.snapshot().over_limit(a), None);
    assert_in_line(&mut big, &mut small);

    // Under the limit again, typing works at every offset, up to it.
    small.apply(&tx(vec![replace(a, 0..0, "<")]), None).unwrap();
    small.apply(&tx(vec![replace(a, 3..3, "-")]), None).unwrap();
    small.apply(&tx(vec![replace(a, 8..8, ">")]), None).unwrap();
    assert_eq!(text(&small, a), "<Sh-ortY>");
    assert!(small.apply(&tx(vec![replace(a, 9..9, "12345678")]), None).is_err());
    small.apply(&tx(vec![replace(a, 9..9, "1234567")]), None).unwrap();
    assert_eq!(text(&small, a), "<Sh-ortY>1234567");
    assert_in_line(&mut big, &mut small);
    assert_eq!(text(&big, a), "<Sh-ortY>1234567");
}

#[test]
fn undo_and_redo_cross_the_limit_in_both_directions() {
    let (mut big, mut small, a) = pair();
    let long = text(&small, a);
    let reads = small.full_reads();
    small.apply(&tx(vec![replace(a, 0..1, "S")]), None).unwrap();
    small.apply(&tx(vec![replace(a, 5..45, "")]), None).unwrap();
    small.apply(&tx(vec![replace(a, 2..2, "++")]), None).unwrap();
    small.apply(&tx(vec![replace(a, 7..7, "!")]), None).unwrap();
    assert_eq!(text(&small, a), "Sh++ort!");

    let steps =
        ["Sh++ort".to_owned(), "Short".to_owned(), format!("S{}", &long[1..]), long.clone()];
    for want in &steps {
        let undone = small.undo().unwrap();
        assert_eq!(undone.changes.changed, [a]);
        assert_eq!(&text(&small, a), want);
        assert_matches_bytes(&small);
    }
    assert!(!small.can_undo());
    assert_eq!(small.snapshot().over_limit(a), Some("text per block"));
    // Undo took the block back past the limit: typing is refused
    // again, and what was undone can still be redone.
    assert!(small.apply(&tx(vec![replace(a, 5..5, "!")]), None).is_err());
    assert!(small.can_redo());

    let steps = [format!("S{}", &long[1..]), "Short".to_owned(), "Sh++ort".to_owned()];
    for want in &steps {
        small.redo().unwrap();
        assert_eq!(&text(&small, a), want);
        assert_matches_bytes(&small);
    }
    small.redo().unwrap();
    assert_eq!(text(&small, a), "Sh++ort!");
    assert!(!small.can_redo());
    assert_eq!(small.full_reads(), reads, "no whole-document read was needed");
    assert_in_line(&mut big, &mut small);
    assert_eq!(text(&big, a), "Sh++ort!");

    // An edit made here while the other replica grows the block: the
    // merged text is held, and undo takes out only what was typed here.
    let mut both = Store::with_limits(registry(), 3, LIMITS);
    both.import(&big.export_snapshot().unwrap()).unwrap();
    both.apply(&tx(vec![replace(a, 0..0, "[")]), None).unwrap();
    big.apply(&tx(vec![replace(a, 8..8, &"y".repeat(30))]), None).unwrap();
    sync(&mut big, &mut both);
    let merged = format!("[Sh++ort!{}", "y".repeat(30));
    assert_eq!(text(&both, a), merged);
    both.undo().unwrap();
    assert_eq!(text(&both, a), merged[1..]);
    both.redo().unwrap();
    assert_eq!(text(&both, a), merged);
    assert_in_line(&mut big, &mut both);
}

#[test]
fn marks_and_properties_past_a_limit_can_shrink_but_not_grow() {
    let mut big = Store::new(registry(), 1);
    let b = add(&mut big, None, 0, "keepers on");
    let mut small = Store::with_limits(registry(), 2, LIMITS);
    small.import(&big.export_snapshot().unwrap()).unwrap();
    let reads = small.full_reads();

    let marks =
        (0..6).step_by(2).map(|at| Op::AddMark { id: b, range: at..at + 1, mark: Mark::Bold });
    big.apply(&tx(marks.collect()), None).unwrap();
    small.import(&big.export_since(&small.version()).unwrap()).unwrap();
    assert_eq!(small.snapshot().over_limit(b), Some("marks per block"));
    let italic = Op::AddMark { id: b, range: 7..8, mark: Mark::Italic };
    assert!(small.apply(&tx(vec![italic.clone()]), None).is_err());
    // Typing inside a run adds none, and taking a mark off removes two.
    small.apply(&tx(vec![replace(b, 10..10, "e")]), None).unwrap();
    small
        .apply(&tx(vec![Op::RemoveMark { id: b, range: 2..3, kind: MarkKind::Bold }]), None)
        .unwrap();
    assert_eq!(small.snapshot().over_limit(b), None);
    small.undo().unwrap();
    assert_eq!(small.snapshot().over_limit(b), Some("marks per block"));
    small.redo().unwrap();
    assert_in_line(&mut big, &mut small);

    let props = (0..5).map(|at| Op::SetProp {
        id: b,
        key: format!("k{at}"),
        value: Some(PropValue::Bool(at % 2 == 0)),
    });
    big.apply(&tx(props.collect()), None).unwrap();
    small.import(&big.export_since(&small.version()).unwrap()).unwrap();
    assert_eq!(small.snapshot().over_limit(b), Some("props per block"));
    assert_eq!(small.snapshot().get(b).unwrap().props.len(), 5);
    let set = |key: &str, value: Option<bool>| {
        tx(vec![Op::SetProp { id: b, key: key.to_owned(), value: value.map(PropValue::Bool) }])
    };
    assert!(small.apply(&set("new", Some(true)), None).is_err());
    small.apply(&set("k0", Some(false)), None).unwrap();
    for key in ["k1", "k2", "k3"] {
        small.apply(&set(key, None), None).unwrap();
    }
    assert_eq!(small.snapshot().over_limit(b), None);
    assert!(small.apply(&set("new", Some(true)), None).is_err(), "at the limit");
    assert_eq!(small.full_reads(), reads, "no whole-document read was needed");
    assert_in_line(&mut big, &mut small);
}

#[test]
fn a_loaded_block_past_a_limit_is_kept_and_structure_is_still_followed() {
    let (mut big, _, a) = pair();
    let mut small = Store::with_limits(registry(), 4, LIMITS);
    small.import(&big.export_snapshot().unwrap()).unwrap();
    assert_eq!(small.snapshot().flat().len(), 2);
    assert_eq!(small.snapshot().over_limit(a), Some("text per block"));
    let reads = small.full_reads();

    // A new block that is past the limit already, under the first.
    let c = add(&mut big, Some(a), 0, &"z".repeat(30));
    big.apply(&tx(vec![Op::MoveBlock { id: c, parent: None, index: 0 }]), None).unwrap();
    small.import(&big.export_since(&small.version()).unwrap()).unwrap();
    assert_eq!(small.snapshot().root()[0], c);
    assert_eq!(small.snapshot().over_limit(c), Some("text per block"));
    assert_eq!(small.full_reads(), reads, "no whole-document read was needed");

    // It can be removed here, and the removal undone.
    small.apply(&tx(vec![Op::RemoveBlock { id: c }]), None).unwrap();
    small.undo().unwrap();
    assert_eq!(text(&small, c), "z".repeat(30));
    // A block made here cannot start past the limit.
    let id = small.ids().next_id();
    let block = para(id, &"w".repeat(17));
    assert!(
        small.apply(&tx(vec![Op::InsertBlock { parent: None, index: 0, block }]), None).is_err()
    );
    assert_in_line(&mut big, &mut small);
}

/// Appends `!` to every touched block that does not end with one.
fn bang() -> Normalizer {
    Box::new(|doc: &Document, changes: &Changes, _: &mut dyn IdSource| {
        let mut ops = Vec::new();
        for id in changes.touched() {
            if let Some(text) = doc.get(id).map(|block| block.content.text().to_owned())
                && !text.ends_with('!')
            {
                ops.push(replace(id, text.len()..text.len(), "!"));
            }
        }
        ops
    })
}

#[test]
fn a_repair_that_stays_refused_holds_back_no_other_repairs() {
    let mut big = Store::new(registry(), 1);
    let a = add(&mut big, None, 0, "short!");
    let b = add(&mut big, None, 1, "keeper!");
    let mut small = Store::with_limits(registry(), 2, LIMITS);
    small.import(&big.export_snapshot().unwrap()).unwrap();
    small.set_normalizer(bang());
    // `a` goes past the text limit, so its repair is refused.
    big.apply(&tx(vec![replace(a, 0..6, &"x".repeat(40))]), None).unwrap();
    small.import(&big.export_since(&small.version()).unwrap()).unwrap();
    assert!(small.repair_error().is_some());
    // A later import that touches only `b` repairs `b`, and still
    // reports the repair of `a` as not made.
    big.apply(&tx(vec![replace(b, 0..7, "kept")]), None).unwrap();
    let changes = small.import(&big.export_since(&small.version()).unwrap()).unwrap();
    assert_eq!(text(&small, b), "kept!");
    assert_eq!(changes.changed, [b]);
    assert!(small.repair_error().is_some());
    assert_matches_bytes(&small);
    // Once `a` is cut down, its repair is made too.
    big.apply(&tx(vec![replace(a, 0..40, "ok")]), None).unwrap();
    small.import(&big.export_since(&small.version()).unwrap()).unwrap();
    assert_eq!(text(&small, a), "ok!");
    assert!(small.repair_error().is_none());
    assert_matches_bytes(&small);
}
