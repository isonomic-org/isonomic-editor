// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Agent sessions: attributed edits, undo apart from the person's, and
//! a stream of text as one undo step (B14).

mod common;

use common::*;
use editor_model::*;
use editor_store::{AgentSession, Store};

fn typed(id: BlockId, at: usize, text: &str) -> Transaction {
    Transaction { ops: vec![replace(id, at..at, text)], selection: None, intent: Intent::Typing }
}

#[test]
fn a_stream_is_one_undo_step() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, None, 0, "Hello");
    let mut agent = AgentSession::start("writer", &store, 100).unwrap();
    agent.begin_stream(Position::new(a, 5)).unwrap();
    for piece in [",", " wor", "ld", "", "!"] {
        agent.stream(piece).unwrap();
    }
    assert_eq!(agent.stream_position(), Some(Position::new(a, 13)));
    assert!(agent.end_stream());
    assert_eq!(text_of(&agent, a), "Hello, world!");

    agent.undo().unwrap();
    assert_eq!(text_of(&agent, a), "Hello", "one undo takes back the whole stream");
    assert!(!agent.store().can_undo(), "the person's edits are not the agent's to undo");
    agent.redo().unwrap();
    assert_eq!(text_of(&agent, a), "Hello, world!");
}

#[test]
fn undo_is_per_actor() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, None, 0, "abc");
    let mut agent = AgentSession::start("helper", &store, 100).unwrap();

    store.apply(&typed(a, 3, "d"), None).unwrap();
    let b = agent.insert_block(None, 1, kinds::PARAGRAPH, InlineText::plain("from agent")).unwrap();
    agent.push(&mut store).unwrap();
    agent.pull(&store).unwrap();
    store.apply(&typed(a, 4, "e"), None).unwrap();
    agent.pull(&store).unwrap();

    // The person's undo takes back the person's two edits, one at a
    // time, and leaves the agent's block between them.
    store.undo().unwrap();
    assert_eq!(text(&store, a), "abcd");
    store.undo().unwrap();
    assert_eq!(text(&store, a), "abc");
    assert_eq!(text(&store, b), "from agent");
    store.undo().unwrap();
    assert_eq!(store.snapshot().flat(), vec![b], "the person's own block goes, the agent's stays");
    assert!(!store.can_undo());
    store.redo().unwrap();

    // The agent's undo takes back only the agent's block.
    agent.pull(&store).unwrap();
    agent.undo().unwrap();
    agent.push(&mut store).unwrap();
    assert!(store.snapshot().get(b).is_none());
    assert_eq!(text(&store, a), "abc");
    assert_eq!(store.snapshot().flat(), vec![a]);
}

#[test]
fn agent_edits_are_attributed() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, None, 0, "mine");
    let mut agent = AgentSession::start("helper", &store, 100).unwrap();
    agent.replace_text(a, 4..4, InlineText::plain(" theirs")).unwrap();
    let b = agent.insert_block(None, 1, kinds::PARAGRAPH, InlineText::plain("new")).unwrap();
    agent.push(&mut store).unwrap();

    assert_eq!(store.author_at(Position::new(a, 0)), Some(1));
    assert_eq!(store.author_at(Position::new(a, 5)), Some(100));
    assert_eq!(store.author_at(Position::new(a, 11)), None, "nothing after the end");
    assert_eq!(store.text_authors(a), vec![1, 100]);
    assert_eq!(store.block_author(a), Some(1));
    assert_eq!(store.block_author(b), Some(100));
    assert_eq!(agent.replica(), 100);
    assert_eq!(agent.name(), "helper");
}

#[test]
fn a_stream_follows_other_edits_and_any_other_edit_ends_it() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, None, 0, "end");
    let mut agent = AgentSession::start("writer", &store, 100).unwrap();
    agent.begin_stream(Position::new(a, 3)).unwrap();
    agent.stream(" one").unwrap();
    agent.push(&mut store).unwrap();
    store.apply(&typed(a, 0, "The "), None).unwrap();
    agent.pull(&store).unwrap();
    agent.stream(" two").unwrap();
    assert_eq!(text_of(&agent, a), "The end one two");

    agent.set_kind(a, kinds::PARAGRAPH).unwrap();
    assert!(agent.stream(" three").is_err(), "the edit ended the stream");
    assert!(!agent.end_stream());
    agent.undo().unwrap();
    assert_eq!(text_of(&agent, a), "The end", "both pieces were one step");
}

#[test]
fn a_stream_into_a_removed_block_fails_without_panicking() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, None, 0, "x");
    let _keep = add(&mut store, None, 1, "y");
    let mut agent = AgentSession::start("writer", &store, 100).unwrap();
    agent.begin_stream(Position::new(a, 1)).unwrap();
    store.apply(&tx(vec![Op::RemoveBlock { id: a }]), None).unwrap();
    agent.pull(&store).unwrap();
    assert!(agent.stream("more").is_err());
    assert!(agent.begin_stream(Position::new(a, 0)).is_err());
    assert!(agent.stream("more").is_err(), "no stream is open");
}

#[test]
fn a_forked_replica_holds_the_document_and_no_history() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, None, 0, "one");
    let fork = store.fork(7).unwrap();
    assert_same(&store.snapshot(), &fork.snapshot());
    assert!(!fork.can_undo());
    assert_eq!(fork.replica(), 7);
    assert_eq!(text(&fork, a), "one");
}

fn text_of(agent: &AgentSession, id: BlockId) -> String {
    agent.read().get(id).unwrap().content.text().to_owned()
}

#[test]
fn a_stream_of_emoji_cjk_and_combining_marks_is_one_step() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, None, 0, "");
    let mut agent = AgentSession::start("writer", &store, 100).unwrap();
    agent.begin_stream(Position::new(a, 0)).unwrap();
    for piece in ["e", "\u{301}", "漢字", "👍🏽", " ok"] {
        agent.stream(piece).unwrap();
    }
    assert_eq!(text_of(&agent, a), "e\u{301}漢字👍🏽 ok");
    agent.undo().unwrap();
    assert_eq!(text_of(&agent, a), "");
}
