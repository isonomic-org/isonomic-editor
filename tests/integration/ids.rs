// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use editor_model::{BlockId, IdSource as _, Selection};
use editor_qa::{Session, registry, sync};
use editor_store::Store;

/// Block IDs are never reused: a replica that reopens its own saved
/// document does not hand out the ID of a block it deleted.
#[test]
fn reopening_does_not_reuse_a_deleted_blocks_id() {
    let mut session = Session::new(5);
    session.type_text("one");
    let doc = session.doc();
    let tx = editor_commands::split_block(&doc, &session.selection, session.store.ids());
    session.run(tx);
    session.type_text("two");
    let deleted: BlockId = *session.doc().root().last().unwrap();
    let tx = editor_model::Transaction::new(editor_model::Intent::Command)
        .op(editor_model::Op::RemoveBlock { id: deleted });
    session.store.apply(&tx, None).unwrap();
    assert!(!session.doc().contains(deleted));
    let bytes = session.store.export_snapshot().unwrap();
    let mut again = Store::open(registry(), 5, &bytes).unwrap();
    let mut fresh = Vec::new();
    for _ in 0..4 {
        fresh.push(again.ids().next_id());
    }
    assert!(!fresh.contains(&deleted), "{deleted} was handed out again: {fresh:?}");
}

/// The same, seen by another replica: the reused ID collides with the
/// block that replica still has from before the deletion reached it.
#[test]
fn a_reused_id_collides_on_another_replica() {
    let mut a = Session::new(5);
    a.type_text("start");
    let mut b = a.join(6);
    let doc = a.doc();
    let tx = editor_commands::split_block(&doc, &a.selection, a.store.ids());
    a.run(tx);
    a.type_text("second");
    sync(&mut a, &mut b);
    let second = *a.doc().root().last().unwrap();
    // `a` deletes the block, saves, and is reopened (a new session of
    // the same replica) before `b` hears of the deletion.
    let tx = editor_model::Transaction::new(editor_model::Intent::Command)
        .op(editor_model::Op::RemoveBlock { id: second });
    a.store.apply(&tx, None).unwrap();
    let mut a = Session {
        store: Store::open(registry(), 5, &a.store.export_snapshot().unwrap()).unwrap(),
        selection: Selection::caret(BlockId(0), 0),
        clipboard: None,
    };
    a.store.set_normalizer(editor_blocks::normalizer());
    a.settle();
    let doc = a.doc();
    a.selection = Selection::caret(doc.root()[0], 0);
    let tx = editor_commands::split_block(&doc, &a.selection, a.store.ids());
    a.run(tx);
    let ids: Vec<BlockId> = a.doc().flat();
    assert!(!ids.contains(&second), "new block took the deleted block's ID {second}");
}

/// The same through an import: a new store for replica 5 that takes in
/// the saved bytes skips the deleted block's ID too.
#[test]
fn importing_own_bytes_does_not_reuse_a_deleted_blocks_id() {
    let mut session = Session::new(5);
    session.type_text("one");
    let doc = session.doc();
    let tx = editor_commands::split_block(&doc, &session.selection, session.store.ids());
    session.run(tx);
    let deleted: BlockId = *session.doc().root().last().unwrap();
    let tx = editor_model::Transaction::new(editor_model::Intent::Command)
        .op(editor_model::Op::RemoveBlock { id: deleted });
    session.store.apply(&tx, None).unwrap();
    let bytes = session.store.export_snapshot().unwrap();
    let mut again = Store::new(registry(), 5);
    again.import(&bytes).unwrap();
    let fresh: Vec<BlockId> = (0..4).map(|_| again.ids().next_id()).collect();
    assert!(!fresh.contains(&deleted), "{deleted} was handed out again: {fresh:?}");
}
