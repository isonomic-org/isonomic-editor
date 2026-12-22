// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use editor_model::{
    BlockDraft, BlockSchema, ChildPolicy, ContentKind, IdSource as _, InlineText, Intent, Op,
    Registry, Transaction, kinds,
};

use super::*;

fn store(replica: u64) -> Store {
    let mut registry = Registry::new();
    let schema = BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any);
    registry.register(schema).unwrap();
    Store::new(Arc::new(registry), replica)
}

fn add(store: &mut Store, text: &str) {
    let block = BlockDraft::new(store.ids().next_id(), kinds::PARAGRAPH);
    let op = Op::InsertBlock { parent: None, index: 0, block: block.text(InlineText::plain(text)) };
    store.apply(&Transaction::new(Intent::Command).op(op), None).unwrap();
}

#[test]
fn an_update_too_large_is_never_taken_for_sent() {
    let mut store = store(1);
    let mut session = SyncSession::new(&store, 1024, 0);
    session.most_message = 3_000;
    assert_eq!(session.flush(&store, 0).unwrap().len(), 1, "a hello");
    session.flush(&store, 1_000).unwrap();
    let text: String = (0..9_000u32).map(|i| char::from(b'a' + (i * i % 23) as u8)).collect();
    add(&mut store, &text);
    assert!(session.flush(&store, 1_100).unwrap().is_empty());
    assert_eq!(session.state(&store), SyncState::Behind);
    assert!(session.next_flush(&store) > 1_100, "not tried again for nothing");
    add(&mut store, "a small one");
    session.flush(&store, 1_200).unwrap();
    assert_eq!(session.state(&store), SyncState::Behind, "the large one is still missing");
    session.most_message = frames::MOST_MESSAGE;
    add(&mut store, "another");
    while session.next_flush(&store) <= 1_300 {
        assert!(!session.flush(&store, 1_300).unwrap().is_empty());
    }
    assert_eq!(session.state(&store), SyncState::Live);
}

#[test]
fn a_session_says_hello_though_it_heard_another_first() {
    let (one, two) = (store(1), store(2));
    let mut first = SyncSession::new(&one, 1024, 0);
    let mut second = SyncSession::new(&two, 1024, 0);
    first.ack = true;
    for frame in first.flush(&one, 0).unwrap() {
        if let Taken::Whole(_, Message::Ack(_)) = Parts::default().take(&frame, 0) {
            second.receive(&frame, 0);
        }
    }
    assert!(second.heard);
    let said = second.flush(&two, 5).unwrap();
    let hello = first.receive(&said[0], 5);
    assert_eq!(hello, Some(Incoming::Hello(2)));
}
