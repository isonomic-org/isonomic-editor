// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Replicated documents whose blocks are not shaped as this store
//! writes them: the snapshot still matches what a fresh read of the
//! bytes gives, and edits land where they were made.

mod common;

use common::*;
use editor_model::*;
use editor_store::Store;
use loro::{ExportMode, LoroDoc, LoroMap, LoroText, TreeParentId};

/// Another replica's document holding `store`'s, written to directly.
fn raw(store: &Store) -> LoroDoc {
    let doc = LoroDoc::new();
    doc.set_peer_id(77).unwrap();
    doc.import(&store.export_snapshot().unwrap()).unwrap();
    doc
}

/// Changes the first root block's map in a copy of `one` and imports
/// the change into a second replica.
fn import_changed(change: impl FnOnce(&LoroMap)) -> Store {
    let mut one = Store::new(registry(), 1);
    add(&mut one, None, 0, "alpha");
    add(&mut one, None, 1, "omega");
    let mut two = Store::open(registry(), 2, &one.export_snapshot().unwrap()).unwrap();
    let doc = raw(&one);
    let version = doc.oplog_vv();
    let tree = doc.get_tree("blocks");
    let node = tree.children(TreeParentId::Root).unwrap()[0];
    change(&tree.get_meta(node).unwrap());
    doc.commit();
    two.import(&doc.export(ExportMode::updates(&version)).unwrap()).unwrap();
    two
}

#[test]
fn a_block_whose_id_is_rewritten_is_read_again() {
    let two = import_changed(|meta| {
        meta.insert("id", BlockId(12345).to_string()).unwrap();
    });
    assert_eq!(two.snapshot().flat()[0], BlockId(12345));
    assert_matches_bytes(&two);
}

#[test]
fn a_block_whose_text_object_is_replaced_is_read_again() {
    let two = import_changed(|meta| {
        let text = meta.insert_container("text", LoroText::new()).unwrap();
        text.insert(0, "beta").unwrap();
    });
    assert_eq!(two.snapshot().len(), 2);
    assert_matches_bytes(&two);
}

#[test]
fn a_block_whose_text_becomes_a_plain_value_is_left_out() {
    let two = import_changed(|meta| {
        meta.insert("text", "plain").unwrap();
    });
    assert_eq!(two.snapshot().len(), 1);
    assert_matches_bytes(&two);
}

#[test]
fn edits_land_in_place_around_a_block_the_snapshot_left_out() {
    let mut one = Store::new(registry(), 1);
    let a = add(&mut one, None, 0, "a");
    add(&mut one, None, 1, "bad");
    let c = add(&mut one, None, 2, "c");
    let d = add(&mut one, None, 3, "d");
    let doc = raw(&one);
    let tree = doc.get_tree("blocks");
    let node = tree.children(TreeParentId::Root).unwrap()[1];
    tree.get_meta(node).unwrap().insert("text", "broken").unwrap();
    doc.commit();
    let mut one = Store::open(registry(), 1, &doc.export(ExportMode::Snapshot).unwrap()).unwrap();
    assert_eq!(one.snapshot().flat(), [a, c, d]);
    let x = add(&mut one, None, 2, "x");
    assert_eq!(one.snapshot().flat(), [a, c, x, d]);
    assert_matches_bytes(&one);
    let y = add(&mut one, None, 1, "y");
    assert_eq!(one.snapshot().flat(), [a, y, c, x, d]);
    assert_matches_bytes(&one);
    let moves = [(a, 1), (d, 0), (a, 4), (y, 2), (c, 0)];
    for (id, index) in moves {
        one.apply(&tx(vec![Op::MoveBlock { id, parent: None, index }]), None).unwrap();
        assert_eq!(one.snapshot().flat()[index], id);
        assert_matches_bytes(&one);
    }
    let inner = add(&mut one, Some(c), 0, "inner");
    assert_eq!(one.snapshot().children(Some(c)), [inner]);
    assert_matches_bytes(&one);
    // Undo and redo keep the two in line too.
    while one.can_undo() {
        one.undo();
        assert_matches_bytes(&one);
    }
    while one.can_redo() {
        one.redo();
        assert_matches_bytes(&one);
    }
    assert_eq!(one.snapshot().children(Some(c)), [inner]);
}
