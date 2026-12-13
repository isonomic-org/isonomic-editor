// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Suggestion mode: edits recorded as suggestions, accepted or rejected
//! one at a time (B14).

mod common;

use common::*;
use editor_model::*;
use editor_store::{Status, Store, Suggested, Suggestions};

#[test]
fn a_recorded_edit_leaves_the_document_until_it_is_accepted() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, None, 0, "Hello world");
    let version = store.version();
    let mut suggestions = Suggestions::new(1);
    let id = suggestions.record(&store, &tx(vec![replace(a, 6..11, "there")]), "Ada", 5).unwrap();
    assert_eq!(store.version(), version, "recording edits nothing");
    assert_eq!(text(&store, a), "Hello world");

    let pending = suggestions.pending(&store);
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].author, "Ada");
    assert_eq!(
        pending[0].edits,
        vec![Suggested::Replace {
            range: Some((Position::new(a, 6), Position::new(a, 11))),
            with: "there".into()
        }]
    );

    // An edit before it moves it; accepting applies it where it is now.
    store.apply(&tx(vec![replace(a, 0..0, "Oh. ")]), None).unwrap();
    suggestions.accept(id, &mut store).unwrap();
    assert_eq!(text(&store, a), "Oh. Hello there");
    assert_eq!(suggestions.suggestion(id, &store).unwrap().status, Status::Accepted);
    assert!(suggestions.accept(id, &mut store).is_err(), "answered once");
    assert!(suggestions.reject(id).is_err());

    store.undo().unwrap();
    assert_eq!(text(&store, a), "Oh. Hello world", "accepting is one undo step");
}

#[test]
fn accept_and_reject_are_per_suggestion() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, None, 0, "one");
    let b = add(&mut store, None, 1, "two");
    let mut suggestions = Suggestions::new(1);
    let insert = Op::InsertBlock { parent: None, index: 1, block: para(BlockId(77), "new") };
    let first = suggestions.record(&store, &tx(vec![insert]), "Ada", 1).unwrap();
    let second = suggestions.record(&store, &tx(vec![Op::RemoveBlock { id: b }]), "Bo", 2).unwrap();
    let third = suggestions
        .record(
            &store,
            &tx(vec![Op::SetKind { id: a, kind: BlockKind::new(kinds::CODE) }]),
            "Cy",
            3,
        )
        .unwrap();

    suggestions.reject(second).unwrap();
    suggestions.accept(first, &mut store).unwrap();
    let flat = store.snapshot().flat();
    assert_eq!(flat.len(), 3);
    assert_eq!(flat[0], a);
    assert_eq!(text(&store, flat[1]), "new", "inserted after the block it followed");
    assert_ne!(flat[1], BlockId(77), "the accepting replica gives the block its own ID");
    assert_eq!(flat[2], b, "the rejected removal did nothing");
    assert_eq!(suggestions.pending(&store).iter().map(|s| s.id).collect::<Vec<_>>(), vec![third]);
    assert_eq!(suggestions.suggestion(second, &store).unwrap().status, Status::Rejected);
}

#[test]
fn a_suggestion_whose_text_is_gone_cannot_be_accepted_and_stays_pending() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, None, 0, "doomed");
    let _b = add(&mut store, None, 1, "kept");
    let mut suggestions = Suggestions::new(1);
    let id = suggestions.record(&store, &tx(vec![replace(a, 0..6, "saved")]), "Ada", 0).unwrap();
    store.apply(&tx(vec![Op::RemoveBlock { id: a }]), None).unwrap();
    let version = store.version();
    assert!(suggestions.accept(id, &mut store).is_err());
    assert_eq!(store.version(), version);
    assert_eq!(suggestions.suggestion(id, &store).unwrap().status, Status::Pending);
    suggestions.reject(id).unwrap();
}

#[test]
fn edits_a_suggestion_cannot_hold_are_refused() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, None, 0, "abc");
    let mut suggestions = Suggestions::new(1);
    let twice = tx(vec![replace(a, 0..1, "x"), replace(a, 2..3, "y")]);
    assert!(suggestions.record(&store, &twice, "A", 0).is_err());
    assert!(suggestions.record(&store, &tx(vec![replace(a, 0..9, "x")]), "A", 0).is_err());
    assert!(suggestions.record(&store, &tx(vec![]), "A", 0).is_err());
    let mark = Op::AddMark { id: a, range: 0..1, mark: Mark::new(MarkKind::Bold, None) };
    assert!(suggestions.record(&store, &tx(vec![mark]), "A", 0).is_err());
    assert!(suggestions.suggestions(&store).is_empty());
}

#[test]
fn a_suggestion_from_another_replica_is_accepted_here() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, None, 0, "Draft");
    let mut other = Store::new(registry(), 100);
    other.import(&store.export_snapshot().unwrap()).unwrap();
    let mut theirs = Suggestions::new(100);
    let id = theirs.record(&other, &tx(vec![replace(a, 5..5, ", reviewed")]), "editor", 9).unwrap();
    let mut ours = Suggestions::new(1);
    ours.import(&theirs.export_since(&ours.version()).unwrap()).unwrap();
    ours.accept(id, &mut store).unwrap();
    assert_eq!(text(&store, a), "Draft, reviewed");
    theirs.import(&ours.export_since(&theirs.version()).unwrap()).unwrap();
    assert_eq!(theirs.suggestion(id, &other).unwrap().status, Status::Accepted);
    let reopened = Suggestions::open(1, &ours.export_snapshot().unwrap()).unwrap();
    assert_eq!(reopened.suggestions(&store).len(), 1);
}
