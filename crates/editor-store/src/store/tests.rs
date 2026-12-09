// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The undo history trimmed to its most commits, with the count kept
//! as steps are recorded, undone and redone.

use std::sync::Arc;

use editor_model::{
    BlockDraft, BlockSchema, ChildPolicy, ContentKind, IdSource, InlineText, Intent, Op, Registry,
    Transaction, kinds,
};

use super::Store;

fn store(max: usize) -> Store {
    let mut registry = Registry::new();
    registry
        .register(BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any))
        .unwrap();
    let mut store = Store::new(Arc::new(registry), 1);
    store.max_commits = max;
    store.undo.set_max_undo_steps(max);
    store
}

fn add(store: &mut Store, text: &str) {
    let id = store.ids().next_id();
    let block = BlockDraft::new(id, kinds::PARAGRAPH).text(InlineText::plain(text));
    let index = store.snapshot().root().len();
    let tx = Transaction {
        ops: vec![Op::InsertBlock { parent: None, index, block }],
        selection: None,
        intent: Intent::Command,
    };
    store.apply(&tx, None).unwrap();
}

/// The running count is the sum of the commits of the steps held.
fn assert_counted(store: &Store) {
    let sum: usize = store.steps.iter().map(|step| step.commits).sum();
    assert_eq!(store.step_commits, sum);
    assert!(sum <= store.max_commits);
}

#[test]
fn the_oldest_steps_go_once_the_history_is_full() {
    let mut store = store(3);
    for text in ["a", "b", "c", "d", "e"] {
        add(&mut store, text);
        assert_counted(&store);
    }
    assert_eq!(store.steps.len(), 3);
    for _ in 0..3 {
        store.undo().unwrap();
        assert_counted(&store);
    }
    assert!(!store.can_undo());
    assert_eq!(store.snapshot().len(), 2, "the two oldest steps stay done");
    store.redo().unwrap();
    store.redo().unwrap();
    assert_counted(&store);
    assert_eq!(store.step_commits, 2);
    // New steps after a redo trim from the front again.
    add(&mut store, "f");
    add(&mut store, "g");
    assert_counted(&store);
    assert_eq!(store.steps.len(), 3);
}

#[test]
fn a_joined_step_counts_each_of_its_commits() {
    let mut store = store(4);
    add(&mut store, "a");
    for text in ["b", "c"] {
        store.join_next(true);
        add(&mut store, text);
    }
    assert_eq!(store.steps.len(), 1);
    assert_eq!(store.step_commits, 3);
    add(&mut store, "d");
    add(&mut store, "e");
    // Five commits are past four: the joined step of three goes whole.
    assert_counted(&store);
    assert_eq!(store.steps.len(), 2);
    assert_eq!(store.step_commits, 2);
}
