// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Anchors as bytes: they decode to the same place, travel to another
//! replica and follow its edits there, and damaged bytes never panic.

mod common;

use common::*;
use editor_model::*;
use editor_store::Store;

const TEXT: &str = "a\u{1f469}\u{200d}\u{1f467} e\u{301} 字b";

fn boundaries(text: &str) -> Vec<usize> {
    (0..=text.len()).filter(|at| is_grapheme_boundary(text, *at)).collect()
}

#[test]
fn an_anchor_decodes_to_where_it_points() {
    let mut store = Store::new(registry(), 1);
    let id = add(&mut store, None, 0, TEXT);
    for at in boundaries(TEXT) {
        for affinity in [Affinity::Before, Affinity::After] {
            let at = Position::new(id, at).with_affinity(affinity);
            let bytes = store.anchor(at).unwrap().encode();
            assert_eq!(bytes[0], 1, "version");
            let back = store.decode_anchor(&bytes).unwrap();
            assert_eq!(back.block(), id);
            assert_eq!(store.resolve(&back), Some(at));
            assert_eq!(back.encode(), bytes);
        }
    }
}

/// Version 1 bytes as this store has always written them: a cell
/// anchor's version 2 changes none of them.
#[test]
fn version_1_bytes_are_unchanged() {
    let mut store = Store::new(registry(), 1);
    let id = add(&mut store, None, 0, "hello");
    let empty = add(&mut store, None, 1, "");
    let block = |n: u8| [n, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0];
    let golden = |id: u8, rest: &[u8]| [&[1][..], &block(id), rest].concat();
    let cases = [
        (
            Position::new(id, 2).with_affinity(Affinity::Before),
            golden(1, &[0, 2, 0, 0, 0, 0, 0, 0, 0, 9, 0, 0, 0, 1, 1, 12, 1, 1, 6, 0, 1, 2]),
        ),
        (
            Position::new(id, 5),
            golden(1, &[1, 5, 0, 0, 0, 0, 0, 0, 0, 7, 0, 0, 0, 0, 1, 1, 6, 0, 2, 5]),
        ),
        (
            Position::new(empty, 0),
            golden(2, &[1, 0, 0, 0, 0, 0, 0, 0, 0, 7, 0, 0, 0, 0, 1, 1, 24, 0, 0, 0]),
        ),
    ];
    for (at, bytes) in cases {
        assert_eq!(store.anchor(at).unwrap().encode(), bytes, "{at:?}");
        assert_eq!(store.resolve(&store.decode_anchor(&bytes).unwrap()), Some(at));
    }
}

#[test]
fn an_anchor_in_empty_text_round_trips() {
    let mut store = Store::new(registry(), 1);
    let id = add(&mut store, None, 0, "");
    let anchor = store.anchor(Position::new(id, 0)).unwrap();
    let back = store.decode_anchor(&anchor.encode()).unwrap();
    assert_eq!(store.resolve(&back), Some(Position::new(id, 0)));
}

#[test]
fn an_anchor_travels_to_another_replica_and_follows_its_edits() {
    let mut one = Store::new(registry(), 1);
    let id = add(&mut one, None, 0, "hello world");
    let mut two = Store::new(registry(), 2);
    sync(&mut one, &mut two);
    let bytes = one.anchor(Position::new(id, 6)).unwrap().encode();
    let there = two.decode_anchor(&bytes).unwrap();
    assert_eq!(two.resolve(&there), Some(Position::new(id, 6)));
    // Text typed before it on either replica moves it along.
    one.apply(&tx(vec![replace(id, 0..0, ">> ")]), None).unwrap();
    two.apply(&tx(vec![replace(id, 5..5, ",")]), None).unwrap();
    sync(&mut one, &mut two);
    assert_eq!(text(&two, id), ">> hello, world");
    assert_eq!(two.resolve(&there), Some(Position::new(id, 10)));
    // Decoded after the edits, it is still at "world".
    let late = two.decode_anchor(&bytes).unwrap();
    assert_eq!(two.resolve(&late), Some(Position::new(id, 10)));
}

#[test]
fn an_anchor_follows_a_split_made_after_it_arrived() {
    let mut one = Store::new(registry(), 1);
    let id = add(&mut one, None, 0, "one two");
    let mut two = Store::new(registry(), 2);
    sync(&mut one, &mut two);
    let there = two.decode_anchor(&one.anchor(Position::new(id, 6)).unwrap().encode()).unwrap();
    // The receiving replica splits the block before the anchor.
    let new = two.ids().next_id();
    let ops = vec![
        replace(id, 3..7, ""),
        Op::InsertBlock { parent: None, index: 1, block: para(new, " two") },
    ];
    two.apply(&tx(ops), None).unwrap();
    assert_eq!(two.resolve(&there), Some(Position::new(new, 3)));
}

#[test]
fn an_anchor_for_a_block_the_receiver_lacks_is_refused() {
    let mut one = Store::new(registry(), 1);
    let id = add(&mut one, None, 0, "only here");
    let two = Store::new(registry(), 2);
    assert!(two.decode_anchor(&one.anchor(Position::new(id, 4)).unwrap().encode()).is_none());
}

#[test]
fn a_marker_from_another_block_is_refused() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, None, 0, "first");
    let b = add(&mut store, None, 1, "second");
    let mut bytes = store.anchor(Position::new(a, 2)).unwrap().encode();
    bytes[1..17].copy_from_slice(&b.0.to_le_bytes());
    assert!(store.decode_anchor(&bytes).is_none());
}

#[test]
fn unknown_versions_and_extra_bytes_are_refused() {
    let mut store = Store::new(registry(), 1);
    let id = add(&mut store, None, 0, TEXT);
    let bytes = store.anchor(Position::new(id, 1)).unwrap().encode();
    // A body of version 1 under version 2 reads as a cell anchor, and
    // names no cell.
    for version in [0, 2, 3, 255] {
        let mut other = bytes.clone();
        other[0] = version;
        assert!(store.decode_anchor(&other).is_none(), "version {version}");
    }
    let mut longer = bytes.clone();
    longer.push(0);
    assert!(store.decode_anchor(&longer).is_none());
    assert!(store.decode_anchor(&[]).is_none());
}

/// A fixed-seed generator, so the run is the same every time.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }
}

/// Whatever the bytes, decoding returns, and what it returns resolves
/// to a grapheme boundary of an existing block.
fn decodes_safely(store: &Store, bytes: &[u8]) {
    if let Some(at) = store.decode_anchor(bytes).and_then(|anchor| store.resolve(&anchor)) {
        let doc = store.snapshot();
        let text = doc.get(at.block).unwrap().content.text();
        assert!(is_grapheme_boundary(text, at.offset), "{bytes:?}");
    }
}

#[test]
fn damaged_bytes_never_panic() {
    let mut store = Store::new(registry(), 1);
    let id = add(&mut store, None, 0, TEXT);
    add(&mut store, None, 1, "next");
    let good: Vec<Vec<u8>> = boundaries(TEXT)
        .into_iter()
        .map(|at| store.anchor(Position::new(id, at)).unwrap().encode())
        .collect();
    let mut rng = Lcg(0x5eed);
    for bytes in &good {
        // Every truncation and every single flipped byte.
        for len in 0..bytes.len() {
            decodes_safely(&store, &bytes[..len]);
        }
        for at in 0..bytes.len() {
            for flip in [0x01, 0x80, 0xff] {
                let mut bad = bytes.clone();
                bad[at] ^= flip;
                decodes_safely(&store, &bad);
            }
        }
        // Random damage of several bytes at once.
        for _ in 0..200 {
            let mut bad = bytes.clone();
            for _ in 0..1 + rng.next() % 4 {
                let at = (rng.next() as usize) % bad.len();
                bad[at] = rng.next() as u8;
            }
            decodes_safely(&store, &bad);
        }
    }
    // Random bytes, some of them under a valid header.
    for _ in 0..2000 {
        let len = (rng.next() % 64) as usize;
        let mut bytes: Vec<u8> = (0..len).map(|_| rng.next() as u8).collect();
        if rng.next().is_multiple_of(2) && bytes.len() > 30 {
            bytes[..17].copy_from_slice(&good[0][..17]);
        }
        decodes_safely(&store, &bytes);
    }
}
