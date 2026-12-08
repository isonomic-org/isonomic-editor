// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use editor_model::{Position, Selection};
use editor_qa::{PIECES, Rng, Session, sync};

/// An anchor taken before remote typing in front of it points at the
/// same character afterwards, whatever the script.
#[test]
fn anchors_follow_remote_typing() {
    for seed in 1..=10 {
        let mut rng = Rng::new(seed);
        let mut a = Session::new(1);
        let text = rng.text(PIECES, 8);
        a.type_text(&text);
        let mut b = a.join(2);
        let id = a.doc().root()[0];
        let at = editor_model::prev_grapheme(&text, text.len());
        let anchor = a.store.anchor(Position::new(id, at)).unwrap();
        let tail = text[at..].to_owned();
        b.selection = Selection::caret(id, 0);
        let insert = rng.text(PIECES, 5);
        b.type_text(&insert);
        sync(&mut a, &mut b);
        let now = a.store.resolve(&anchor).unwrap();
        let doc = a.doc();
        let current = doc.get(id).unwrap().content.text();
        assert_eq!(&current[now.offset..], tail, "seed {seed}");
    }
}

/// An anchor in a block another replica deleted resolves to nothing
/// or to a place that exists; it never panics.
#[test]
fn anchors_in_deleted_blocks() {
    let mut a = Session::new(1);
    a.type_text("first");
    let doc = a.doc();
    let tx = editor_commands::split_block(&doc, &a.selection, a.store.ids());
    a.run(tx);
    a.type_text("second");
    let mut b = a.join(2);
    let second = a.doc().root()[1];
    let anchor = a.store.anchor(Position::new(second, 3)).unwrap();
    let tx = editor_model::Transaction::new(editor_model::Intent::Command)
        .op(editor_model::Op::RemoveBlock { id: second });
    b.store.apply(&tx, None).unwrap();
    sync(&mut a, &mut b);
    if let Some(at) = a.store.resolve(&anchor) {
        assert!(a.doc().contains(at.block));
    }
}

/// An anchor at an offset past the text or off a character boundary
/// is refused, not clamped into a wrong place.
#[test]
fn anchors_at_bad_offsets() {
    let mut a = Session::new(1);
    a.type_text("e\u{301}x");
    let id = a.doc().root()[0];
    assert!(a.store.anchor(Position::new(id, 99)).is_none());
    assert!(a.store.anchor(Position::new(id, 2)).is_none());
}
