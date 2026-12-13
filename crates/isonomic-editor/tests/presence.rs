// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Presence through the embedding surface: a peer's caret is shown and
//! follows edits, and the document and its history never change.

extern crate ui as gpui;

use isonomic_editor::model::{Position, Selection};
use isonomic_editor::{Editor, Options};
use ui::TestAppContext;

fn pair(cx: &mut TestAppContext) -> (Editor, Editor) {
    cx.update(isonomic_editor::init);
    let a = cx.update(|cx| Editor::from_markdown("hello world\n", Options::new(1), cx));
    let bytes = cx.read(|cx| a.save(cx)).unwrap();
    let b = cx.update(|cx| Editor::open(&bytes, Options::new(2), cx)).unwrap();
    cx.run_until_parked();
    (a, b)
}

#[ui::test]
fn a_peer_is_shown_where_its_caret_is_and_nothing_is_written(cx: &mut TestAppContext) {
    let (a, b) = pair(cx);
    let block = cx.read(|cx| a.document(cx).flat()[0]);
    let at = Position::new(block, 6);
    cx.update(|cx| a.select(Selection::Text { anchor: at, head: at }, cx));
    let bytes = cx.read(|cx| a.presence_update("Ada", 1, cx));
    let version = cx.read(|cx| b.version(cx));
    let saved = cx.read(|cx| b.save(cx)).unwrap();

    assert!(cx.update(|cx| b.receive_presence(&bytes, 10, cx)));
    assert!(!cx.update(|cx| b.receive_presence(&bytes, 11, cx)), "the same update again is stale");
    cx.run_until_parked();
    let peers = cx.read(|cx| b.peers(cx));
    assert_eq!(peers.len(), 1);
    assert_eq!(peers[0].name, "Ada");
    assert_eq!(peers[0].replica, 1);
    assert_eq!(peers[0].selection, Some(Selection::Text { anchor: at, head: at }));
    assert_eq!(cx.read(|cx| b.version(cx)), version);
    assert_eq!(cx.read(|cx| b.save(cx)).unwrap(), saved);
    assert!(!cx.read(|cx| b.can_undo(cx)));

    assert_eq!(cx.update(|cx| b.expire_presence(100_000, 1_000, cx)), vec![1]);
    assert!(cx.read(|cx| b.peers(cx)).is_empty());
    assert!(!cx.update(|cx| b.remove_peer(1, cx)));
}

#[ui::test]
fn damaged_presence_is_refused(cx: &mut TestAppContext) {
    let (_a, b) = pair(cx);
    assert!(!cx.update(|cx| b.receive_presence(&[1, 2, 3], 0, cx)));
    let own = cx.read(|cx| b.presence_update("Me", 1, cx));
    assert!(!cx.update(|cx| b.receive_presence(&own, 0, cx)));
    assert!(cx.read(|cx| b.peers(cx)).is_empty());
}
