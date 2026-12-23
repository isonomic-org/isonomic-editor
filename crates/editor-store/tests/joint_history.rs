// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! One undo history over a page and the documents shared in it (B53).

mod common;

use common::*;
use editor_model::*;
use editor_store::{JointHistory, Store};

/// A page and two shared documents, with a paragraph each that is no
/// undo step.
fn stores() -> ([Store; 3], [BlockId; 3]) {
    let mut stores = [1, 1, 1].map(|replica| Store::new(registry(), replica));
    let history = stores[0].joint_history().clone();
    let ids = stores.each_mut().map(|store| {
        let id = store.ids().next_id();
        let block = BlockDraft::new(id, kinds::PARAGRAPH);
        let insert = Op::InsertBlock { parent: None, index: 0, block };
        store.apply_unrecorded(&tx(vec![insert])).unwrap();
        store.join_history(&history);
        id
    });
    (stores, ids)
}

/// Types `text` at the end of a store's paragraph, as a person would.
fn typed(store: &mut Store, id: BlockId, text: &str) {
    let at = store.snapshot().get(id).unwrap().content.len();
    let op = Op::ReplaceText { id, range: at..at, with: InlineText::plain(text) };
    let selection = Some(Selection::caret(id, at + text.len()));
    let tx = Transaction { ops: vec![op], selection, intent: Intent::Typing };
    store.apply(&tx, Some(&Selection::caret(id, at))).unwrap();
}

fn texts(stores: &[Store; 3], ids: &[BlockId; 3]) -> [String; 3] {
    [0, 1, 2].map(|at| stores[at].snapshot().get(ids[at]).unwrap().content.text().to_owned())
}

fn undo(stores: &mut [Store; 3]) -> bool {
    JointHistory::next_undo(&*stores).is_some_and(|at| stores[at].undo().is_some())
}

fn redo(stores: &mut [Store; 3]) -> bool {
    JointHistory::next_redo(&*stores).is_some_and(|at| stores[at].redo().is_some())
}

#[test]
fn undo_and_redo_follow_the_order_things_were_done_in() {
    let (mut stores, ids) = stores();
    assert!(!undo(&mut stores), "what the documents start with is no step");
    // Typing goes on with a step only while nothing else was done.
    for (at, text) in [(0, "a"), (0, "b"), (1, "c"), (0, "d"), (2, "e")] {
        typed(&mut stores[at], ids[at], text);
    }
    let states =
        [["abd", "c", "e"], ["abd", "c", ""], ["ab", "c", ""], ["ab", "", ""], ["", "", ""]];
    assert_eq!(texts(&stores, &ids), states[0]);
    for state in &states[1..] {
        assert!(undo(&mut stores));
        assert_eq!(texts(&stores, &ids), *state);
    }
    assert!(!undo(&mut stores));
    for state in states[..4].iter().rev() {
        assert!(redo(&mut stores));
        assert_eq!(texts(&stores, &ids), *state);
    }
    assert!(!redo(&mut stores));
    assert!(undo(&mut stores), "what was done again can be undone again");
    assert_eq!(texts(&stores, &ids), states[1]);
}

#[test]
fn a_change_in_one_ends_redo_in_all() {
    let (mut stores, ids) = stores();
    typed(&mut stores[0], ids[0], "a");
    typed(&mut stores[1], ids[1], "b");
    undo(&mut stores);
    undo(&mut stores);
    assert!(stores[0].can_redo() && stores[1].can_redo());
    typed(&mut stores[2], ids[2], "c");
    assert!(stores.iter().all(|store| !store.can_redo()));
    assert!(!redo(&mut stores));
    assert!(stores[1].redo().is_none(), "nor when asked directly");
    assert_eq!(texts(&stores, &ids), ["", "", "c"]);
}

#[test]
fn a_store_of_its_own_is_as_before() {
    let mut store = Store::new(registry(), 1);
    let id = add(&mut store, None, 0, "");
    typed(&mut store, id, "a");
    typed(&mut store, id, "b");
    // What is settled in between is no step and breaks no run.
    let prop = Op::SetProp { id, key: "level".into(), value: Some(PropValue::Int(2)) };
    store.apply_unrecorded(&tx(vec![prop])).unwrap();
    typed(&mut store, id, "c");
    store.undo().unwrap();
    assert_eq!(store.snapshot().get(id).unwrap().content.text(), "");
    assert!(store.can_redo());
}
