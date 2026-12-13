// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Presence: other replicas' carets and selections, kept beside the
//! document and never written to it.

mod common;

use common::*;
use editor_model::*;
use editor_store::{Presence, Store};

fn caret(block: BlockId, offset: usize) -> Selection {
    let at = Position::new(block, offset);
    Selection::Text { anchor: at, head: at }
}

fn pair() -> (Store, Store, BlockId) {
    let mut a = Store::new(registry(), 1);
    let mut b = Store::new(registry(), 2);
    let id = add(&mut a, None, 0, "hello world");
    sync(&mut a, &mut b);
    (a, b, id)
}

#[test]
fn a_peer_caret_lands_in_the_same_text_and_follows_edits() {
    let (mut a, mut b, id) = pair();
    let bytes = Presence::encode(&a, "Ada", 1, Some(&caret(id, 6)));
    let mut seen = Presence::new();
    assert!(seen.receive(&b, &bytes, 0));

    // B types before the caret: it moves with the text.
    b.apply(&tx(vec![replace(id, 0..0, ">> ")]), None).unwrap();
    let peers = seen.peers(&b);
    assert_eq!(peers.len(), 1);
    assert_eq!(peers[0].name, "Ada");
    assert_eq!(peers[0].replica, 1);
    assert_eq!(peers[0].selection, Some(caret(id, 9)));
    sync(&mut a, &mut b);
}

#[test]
fn presence_is_never_written_to_the_document() {
    let (a, b, id) = pair();
    let version = b.version();
    let before = b.export_snapshot().unwrap();
    let mut seen = Presence::new();
    let range = Selection::Text { anchor: Position::new(id, 0), head: Position::new(id, 5) };
    for seq in 1..20 {
        assert!(seen.receive(&b, &Presence::encode(&a, "Ada", seq, Some(&range)), seq));
    }
    seen.expire(1_000_000, 10);
    assert_eq!(b.version(), version, "no history was added");
    assert_eq!(b.export_snapshot().unwrap(), before);
    assert!(!b.can_undo());
}

#[test]
fn stale_own_and_damaged_updates_are_ignored() {
    let (a, b, id) = pair();
    let mut seen = Presence::new();
    assert!(seen.receive(&b, &Presence::encode(&a, "Ada", 5, Some(&caret(id, 1))), 0));
    assert!(!seen.receive(&b, &Presence::encode(&a, "Ada", 4, Some(&caret(id, 2))), 1));
    assert_eq!(seen.peers(&b)[0].selection, Some(caret(id, 1)));
    assert!(!seen.receive(&b, &Presence::encode(&b, "Me", 1, None), 1), "own presence");

    let good = Presence::encode(&a, "Ada", 9, Some(&caret(id, 3)));
    for cut in 0..good.len() {
        assert!(!seen.receive(&b, &good[..cut], 2), "cut at {cut}");
    }
    let mut longer = good.clone();
    longer.push(0);
    assert!(!seen.receive(&b, &longer, 2));
    for i in 0..good.len() {
        let mut bent = good.clone();
        bent[i] ^= 0xff;
        // A bent byte may still read as some update; it must not panic.
        let _ = seen.receive(&b, &bent, 2);
        let _ = seen.peers(&b);
    }
}

#[test]
fn peers_expire_and_leave() {
    let (a, b, id) = pair();
    let mut c = Store::new(registry(), 3);
    c.import(&a.export_snapshot().unwrap()).unwrap();
    let mut seen = Presence::new();
    seen.receive(&b, &Presence::encode(&a, "Ada", 1, Some(&caret(id, 0))), 100);
    seen.receive(&b, &Presence::encode(&c, "Cy", 1, None), 900);
    assert_eq!(seen.expire(1000, 500), vec![1]);
    assert_eq!(seen.peers(&b)[0].replica, 3);
    assert_eq!(seen.peers(&b)[0].selection, None);
    assert!(seen.remove(3));
    assert!(seen.is_empty());
}

#[test]
fn a_selection_in_removed_text_is_dropped_and_block_selections_keep_what_is_left() {
    let (mut a, mut b, id) = pair();
    let other = add(&mut a, None, 1, "second");
    sync(&mut a, &mut b);
    let mut seen = Presence::new();
    seen.receive(&b, &Presence::encode(&a, "Ada", 1, Some(&Selection::Blocks(vec![id, other]))), 0);
    b.apply(&tx(vec![Op::RemoveBlock { id }]), None).unwrap();
    assert_eq!(seen.peers(&b)[0].selection, Some(Selection::Blocks(vec![other])));
    assert!(seen.receive(&b, &Presence::encode(&a, "Ada", 2, Some(&caret(id, 2))), 0));
    assert_eq!(seen.peers(&b)[0].selection, None, "its block is gone here");
}

#[test]
fn long_names_are_cut_on_a_character_boundary() {
    let (a, b, _) = pair();
    let name = "é".repeat(300);
    let mut seen = Presence::new();
    assert!(seen.receive(&b, &Presence::encode(&a, &name, 1, None), 0));
    let got = &seen.peers(&b)[0].name;
    assert!(got.len() <= 256 && got.chars().all(|c| c == 'é'));
}
