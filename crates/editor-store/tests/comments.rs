// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Comment threads beside the document (B20).

mod common;

use common::*;
use editor_model::*;
use editor_store::{Comments, Message, Store, Target};

fn msg(author: &str, text: &str, at: u64) -> Message {
    Message { author: author.into(), text: text.into(), at }
}

fn range(id: BlockId, from: usize, to: usize) -> Target {
    Target::Range(Some((Position::new(id, from), Position::new(id, to))))
}

#[test]
fn a_thread_follows_its_text_through_edits() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, None, 0, "the quick fox");
    let mut comments = Comments::new(1);
    let id = comments
        .start(&store, Position::new(a, 4), Position::new(a, 9), msg("Ada", "faster?", 10))
        .unwrap();
    assert_eq!(comments.thread(id, &store).unwrap().target, range(a, 4, 9));

    store.apply(&tx(vec![replace(a, 0..0, "Look: ")]), None).unwrap();
    assert_eq!(comments.thread(id, &store).unwrap().target, range(a, 10, 15));
    store.apply(&tx(vec![replace(a, 12..12, "ui")]), None).unwrap();
    assert_eq!(comments.thread(id, &store).unwrap().target, range(a, 10, 17), "grows inside");
}

#[test]
fn resolve_reopen_reply_and_delete_never_edit_the_document() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, None, 0, "text");
    let version = store.version();
    let mut comments = Comments::new(1);
    let id = comments
        .start(&store, Position::new(a, 0), Position::new(a, 4), msg("Ada", "one", 1))
        .unwrap();
    comments.reply(id, msg("Bo", "two", 2)).unwrap();
    comments.set_resolved(id, true).unwrap();
    assert!(comments.thread(id, &store).unwrap().resolved);
    comments.set_resolved(id, false).unwrap();
    let thread = comments.thread(id, &store).unwrap();
    assert!(!thread.resolved);
    assert_eq!(thread.messages, vec![msg("Ada", "one", 1), msg("Bo", "two", 2)]);
    assert_eq!(thread.block, a);
    comments.delete(id).unwrap();
    assert!(comments.thread(id, &store).is_none());
    assert!(comments.reply(id, msg("Bo", "late", 3)).is_err());
    assert!(comments.set_resolved(id, true).is_err());
    assert_eq!(store.version(), version);
    assert!(store.undo().is_some(), "only the block insert is in the history");
    assert!(!store.can_undo());
}

#[test]
fn threads_sync_between_replicas_and_ids_are_not_reused() {
    let mut a = Store::new(registry(), 1);
    let mut b = Store::new(registry(), 2);
    let block = add(&mut a, None, 0, "shared words");
    sync(&mut a, &mut b);
    let mut ca = Comments::new(1);
    let mut cb = Comments::new(2);
    let first =
        ca.start(&a, Position::new(block, 0), Position::new(block, 6), msg("A", "x", 0)).unwrap();
    cb.import(&ca.export_since(&cb.version()).unwrap()).unwrap();
    cb.set_resolved(first, true).unwrap();
    let second = cb.start_on_block(&b, block, msg("B", "whole", 0)).unwrap();
    ca.import(&cb.export_since(&ca.version()).unwrap()).unwrap();

    let threads = ca.threads(&a);
    assert_eq!(threads.len(), 2);
    assert!(ca.thread(first, &a).unwrap().resolved);
    assert_eq!(ca.thread(second, &a).unwrap().target, Target::Block(block));
    assert_eq!(cb.thread(first, &b).unwrap().target, range(block, 0, 6), "lands in B's text");
    assert_eq!(ca.threads_in(block, &a).len(), 2);

    // A replica reopened from bytes gives out new IDs only.
    let mut again = Comments::open(1, &ca.export_snapshot().unwrap()).unwrap();
    let third = again.start_on_block(&a, block, msg("A", "new", 0)).unwrap();
    assert!(third != first && third != second);
}

#[test]
fn a_thread_whose_text_is_gone_has_no_range_and_stays() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, None, 0, "gone soon");
    let _b = add(&mut store, None, 1, "stays");
    let mut comments = Comments::new(1);
    let id =
        comments.start(&store, Position::new(a, 0), Position::new(a, 4), msg("A", "?", 0)).unwrap();
    store.apply(&tx(vec![Op::RemoveBlock { id: a }]), None).unwrap();
    let thread = comments.thread(id, &store).unwrap();
    assert_eq!(thread.target, Target::Range(None));
    assert!(comments.threads_in(a, &store).is_empty());
    store.undo().unwrap();
    assert_eq!(comments.thread(id, &store).unwrap().target, range(a, 0, 4), "back with its text");
}

#[test]
fn bad_starts_and_limits_are_refused() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, None, 0, "abc");
    let b = add(&mut store, None, 1, "def");
    let mut comments = Comments::new(1);
    assert!(
        comments.start(&store, Position::new(a, 2), Position::new(a, 1), msg("A", "", 0)).is_err()
    );
    assert!(
        comments.start(&store, Position::new(b, 0), Position::new(a, 1), msg("A", "", 0)).is_err()
    );
    assert!(
        comments.start(&store, Position::new(a, 0), Position::new(a, 9), msg("A", "", 0)).is_err()
    );
    let missing = BlockId(u128::MAX);
    assert!(comments.start_on_block(&store, missing, msg("A", "", 0)).is_err());
    let long = "x".repeat(editor_store::MOST_COMMENT_BYTES + 1);
    assert!(comments.start_on_block(&store, a, msg("A", &long, 0)).is_err());
    let id = comments
        .start(&store, Position::new(a, 1), Position::new(b, 2), msg("A", "across", 0))
        .unwrap();
    assert_eq!(
        comments.thread(id, &store).unwrap().target,
        Target::Range(Some((Position::new(a, 1), Position::new(b, 2))))
    );
    for i in 1..editor_store::MOST_MESSAGES {
        comments.reply(id, msg("A", "more", i as u64)).unwrap();
    }
    assert!(comments.reply(id, msg("A", "one too many", 0)).is_err());
    assert!(comments.import(b"not a record").is_err());
    assert_eq!(comments.threads(&store).len(), 1);
}
