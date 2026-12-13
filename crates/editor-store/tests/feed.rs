// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The change feed (B20).

mod common;

use common::*;
use editor_model::*;
use editor_store::{FeedItem, Origin, Store};

fn changes(items: Vec<FeedItem>) -> Vec<editor_store::ChangeEvent> {
    items
        .into_iter()
        .map(|item| match item {
            FeedItem::Change(event) => *event,
            FeedItem::Resync => panic!("unexpected resync"),
        })
        .collect()
}

#[test]
fn every_change_is_published_in_order_with_its_origin() {
    let mut store = Store::new(registry(), 1);
    let feed = store.subscribe(100);
    let a = add(&mut store, None, 0, "one");
    let typing =
        Transaction { ops: vec![replace(a, 3..3, "!")], selection: None, intent: Intent::Typing };
    store.apply(&typing, None).unwrap();
    store.undo().unwrap();
    store.redo().unwrap();
    let events = changes(feed.drain());
    let origins: Vec<Origin> = events.iter().map(|e| e.origin).collect();
    assert_eq!(
        origins,
        vec![
            Origin::Local(Intent::Command),
            Origin::Local(Intent::Typing),
            Origin::Undo,
            Origin::Redo
        ]
    );
    assert_eq!(events.iter().map(|e| e.seq).collect::<Vec<_>>(), vec![1, 2, 3, 4]);
    assert!(events.iter().all(|e| e.replicas == vec![1]));
    assert_eq!(events[0].changes.added, vec![a]);
    assert_eq!(events[1].changes.text, vec![(a, 3..4)]);
    assert_eq!(events[1].blocks(), vec![a]);
    assert!(feed.is_empty(), "draining empties the feed");
}

#[test]
fn remote_changes_name_the_replicas_that_sent_them() {
    let mut a = Store::new(registry(), 1);
    let mut b = Store::new(registry(), 2);
    let id = add(&mut a, None, 0, "shared");
    let feed = b.subscribe(100);
    sync(&mut a, &mut b);
    let events = changes(feed.drain());
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].origin, Origin::Remote);
    assert_eq!(events[0].replicas, vec![1]);
    assert_eq!(events[0].changes.added, vec![id]);

    // Importing what it already has changes nothing and publishes nothing.
    let again = a.export_since(&[]).unwrap_or_default();
    let _ = b.import(&again);
    assert!(feed.is_empty());
}

#[test]
fn a_change_that_does_nothing_is_not_published_and_unrecorded_ones_are() {
    let mut store = Store::new(registry(), 1);
    let feed = store.subscribe(100);
    let id = store.ids().next_id();
    store
        .apply_unrecorded(&tx(vec![Op::InsertBlock {
            parent: None,
            index: 0,
            block: para(id, "x"),
        }]))
        .unwrap();
    store.apply(&tx(vec![]), None).unwrap();
    assert!(store.undo().is_none());
    let events = changes(feed.drain());
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].origin, Origin::Unrecorded);
}

#[test]
fn a_feed_that_falls_behind_is_told_to_read_again() {
    let mut store = Store::new(registry(), 1);
    let feed = store.subscribe(2);
    let a = add(&mut store, None, 0, "");
    for i in 0..5 {
        store.apply(&tx(vec![replace(a, i..i, "x")]), None).unwrap();
    }
    let items = feed.drain();
    assert_eq!(items[0], FeedItem::Resync, "{items:?}");
    assert!(items.len() <= 2);
    // After reading again it follows on.
    store.apply(&tx(vec![replace(a, 0..0, "y")]), None).unwrap();
    let items = feed.drain();
    assert!(matches!(&items[..], [FeedItem::Change(e)] if e.changes.text == vec![(a, 0..1)]));
}

#[test]
fn feeds_are_independent_and_dropping_one_unsubscribes_it() {
    let mut store = Store::new(registry(), 1);
    let first = store.subscribe(100);
    let second = store.subscribe(100);
    add(&mut store, None, 0, "a");
    drop(second);
    add(&mut store, None, 1, "b");
    assert_eq!(first.len(), 2);
    let late = store.subscribe(100);
    add(&mut store, None, 2, "c");
    assert_eq!(late.len(), 1, "a feed starts from when it subscribed");
    assert_eq!(changes(late.drain())[0].seq, 3);
}
