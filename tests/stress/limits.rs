// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Content at and past the limits degrades and never panics.

use editor_commands as cmd;
use editor_model::{
    BlockDraft, IdSource as _, Intent, Limits, Op, PropValue, Selection, Transaction, kinds,
};
use editor_qa::{Session, assert_valid, registry, sync};
use editor_store::Store;

/// Nesting past the depth limit is refused, and a remote document
/// nested deeper than the local limit opens without a panic.
#[test]
fn nesting_past_the_depth_limit() {
    let limits = Limits::default();
    let mut session = Session::new(1);
    let mut parent = session.doc().root()[0];
    let mut refused = false;
    for _ in 0..limits.depth + 5 {
        let id = session.store.ids().next_id();
        let tx = Transaction::new(Intent::Command).op(Op::InsertBlock {
            parent: Some(parent),
            index: 0,
            block: BlockDraft::new(id, kinds::PARAGRAPH),
        });
        if session.store.apply(&tx, None).is_err() {
            refused = true;
            break;
        }
        parent = id;
    }
    assert!(refused);
    assert_valid(&session.doc(), "deep");
    let deep = Limits { depth: 200, ..Limits::default() };
    let mut wide = Session::with_limits(2, deep);
    let mut parent = wide.doc().root()[0];
    for _ in 0..100 {
        let id = wide.store.ids().next_id();
        let block = BlockDraft::new(id, kinds::PARAGRAPH);
        let tx = Transaction::new(Intent::Command).op(Op::InsertBlock {
            parent: Some(parent),
            index: 0,
            block,
        });
        wide.store.apply(&tx, None).unwrap();
        parent = id;
    }
    let bytes = wide.store.export_snapshot().unwrap();
    let opened = Store::open(registry(), 3, &bytes).unwrap();
    assert!(opened.snapshot().len() <= limits.depth);
    assert_valid(&opened.snapshot(), "opened deep");
}

/// Text past the per-block limit is refused whole; the document keeps
/// working.
#[test]
fn text_past_the_limit_is_refused() {
    let mut session = Session::new(1);
    let big = "x".repeat(Limits::default().text_bytes + 1);
    let doc = session.doc();
    assert!(!session.run(cmd::insert_text(&doc, &session.selection, &big, None)));
    let fits = "y".repeat(Limits::default().text_bytes);
    let doc = session.doc();
    assert!(session.run(cmd::insert_text(&doc, &session.selection, &fits, None)));
    let doc = session.doc();
    assert!(!session.run(cmd::insert_text(&doc, &session.selection, "z", None)));
    session.type_text("z");
    assert_valid(&session.doc(), "full block");
}

/// The block limit is enforced on a local paste and on an import from a
/// replica with a higher limit.
#[test]
fn blocks_past_the_limit() {
    let small = Limits { blocks: 50, ..Limits::default() };
    let mut session = Session::with_limits(1, small.clone());
    let tx = editor_qa::flat_paragraphs(&mut session.store, 60);
    assert!(session.store.apply(&tx, None).is_err());
    assert_eq!(session.doc().len(), 1);
    let mut big = Session::with_limits(2, Limits::default());
    let tx = editor_qa::flat_paragraphs(&mut big.store, 80);
    big.store.apply(&tx, None).unwrap();
    let bytes = big.store.export_snapshot().unwrap();
    let opened = Store::with_limits(registry(), 3, small);
    let mut opened = opened;
    opened.import(&bytes).unwrap();
    assert!(opened.snapshot().len() <= 50);
    assert_valid(&opened.snapshot(), "imported past the block limit");
}

/// A remote edit that makes a block's text larger than the local limit
/// is held as the replica holds it, so both replicas show the same
/// text and offsets mean the same in both; the block is flagged, cannot
/// grow here, and is left out once it passes the ceiling.
#[test]
fn remote_text_past_the_local_limit() {
    let small = Limits { text_bytes: 64, ..Limits::default() };
    let ceiling = small.held_text_bytes();
    let mut local = Session::with_limits(1, small);
    let mut remote = local.join(2);
    let id = remote.doc().root()[0];
    remote.type_text(&"w".repeat(100));
    sync(&mut local, &mut remote);
    let doc = local.doc();
    let block = doc.get(id).unwrap();
    assert_eq!(block.content.text(), "w".repeat(100), "held as the replica holds it");
    assert!(doc.over_limit(id).is_some(), "flagged as past a limit");
    assert_eq!(doc.get(id), remote.doc().get(id), "the replicas agree");
    assert_valid(&doc, "remote text past the local limit");
    // Typing here would grow it: refused.
    local.selection = Selection::caret(id, 0);
    local.type_text("z");
    assert_eq!(local.doc().get(id).unwrap().content.len(), 100);
    // Past the ceiling, the block is left out here and stays in the replica.
    remote.type_text(&"w".repeat(ceiling + 1 - 100));
    sync(&mut local, &mut remote);
    assert!(local.doc().get(id).is_none(), "past the ceiling, left out");
    assert_valid(&local.doc(), "remote text past the ceiling");
    // Cut back down elsewhere, it comes back as the replica holds it.
    let tx = Transaction::new(Intent::Command).op(Op::ReplaceText {
        id,
        range: 10..ceiling + 1,
        with: Default::default(),
    });
    remote.store.apply(&tx, None).unwrap();
    sync(&mut local, &mut remote);
    assert_eq!(local.doc().get(id), remote.doc().get(id));
    assert_eq!(local.doc().get(id).unwrap().content.len(), 10);
}

/// A property value of any size is accepted: the limit counts keys,
/// not bytes.
#[test]
#[ignore = "BUG-09"]
fn a_huge_property_value_is_refused() {
    let mut session = Session::new(1);
    let id = session.doc().root()[0];
    let value = PropValue::Text("p".repeat(4 << 20));
    let tx = Transaction::new(Intent::Command).op(Op::SetProp {
        id,
        key: "icon".into(),
        value: Some(value),
    });
    assert!(session.store.apply(&tx, None).is_err(), "a 4 MiB property was accepted");
}

/// Marks up to the run limit, then one more, which is refused.
#[test]
fn marks_past_the_run_limit() {
    let limits = Limits { runs: 200, ..Limits::default() };
    let mut session = Session::with_limits(1, limits);
    session.type_text(&"ab".repeat(300));
    let id = session.doc().root()[0];
    let mut refused = 0;
    for start in (0..600).step_by(2) {
        let doc = session.doc();
        let sel = Selection::range(id, start, start + 1);
        if !session.run(cmd::toggle_mark(&doc, &sel, editor_model::MarkKind::Bold, None)) {
            refused += 1;
        }
    }
    assert!(refused > 0);
    let doc = session.doc();
    assert!(doc.get(id).unwrap().content.to_inline().runs().len() <= 200);
    assert_valid(&doc, "many marks");
}
