// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Damaged saved bytes and updates are refused or read; never a panic.

use editor_qa::{Rng, Session, assert_valid, registry};
use editor_store::Store;

fn damaged(rng: &mut Rng, bytes: &[u8]) -> Vec<u8> {
    let mut out = bytes.to_vec();
    match rng.below(4) {
        0 => out.truncate(rng.below(bytes.len())),
        1 => {
            for _ in 0..1 + rng.below(4) {
                let at = rng.below(out.len());
                out[at] ^= 1 << rng.below(8);
            }
        }
        2 => {
            let at = rng.below(out.len());
            out[at] = rng.next_u64() as u8;
        }
        _ => {
            let at = rng.below(out.len());
            let extra: Vec<u8> = (0..rng.below(16)).map(|_| rng.next_u64() as u8).collect();
            out.splice(at..at, extra);
        }
    }
    out
}

fn sample() -> (Session, Vec<u8>, Vec<u8>) {
    let mut rng = Rng::new(3);
    let mut session = Session::new(1);
    for _ in 0..40 {
        session.act(&mut rng);
    }
    let snapshot = session.store.export_snapshot().unwrap();
    let base = session.store.version();
    for _ in 0..10 {
        session.act(&mut rng);
    }
    let update = session.store.export_since(&base).unwrap();
    (session, snapshot, update)
}

#[test]
fn damaged_snapshots_never_panic() {
    let (_, snapshot, _) = sample();
    let mut rng = Rng::new(17);
    for round in 0..300 {
        let bytes = damaged(&mut rng, &snapshot);
        if let Ok(store) = Store::open(registry(), 9, &bytes) {
            assert!(store.snapshot().len() <= 50_000, "round {round}");
        }
    }
}

#[test]
fn damaged_updates_never_panic() {
    let (session, _, update) = sample();
    let mut rng = Rng::new(23);
    for round in 0..300 {
        let bytes = damaged(&mut rng, &update);
        let mut other = session.join(5);
        let _ = other.store.import(&bytes);
        other.settle();
        assert!(!other.doc().is_empty(), "round {round}");
    }
}

#[test]
fn version_markers_that_are_garbage() {
    let (session, _, _) = sample();
    let mut rng = Rng::new(29);
    for _ in 0..200 {
        let junk: Vec<u8> = (0..rng.below(40)).map(|_| rng.next_u64() as u8).collect();
        let _ = session.store.export_since(&junk);
    }
    let _ = Store::open(registry(), 1, &[]);
    assert_valid(&session.doc(), "after garbage versions");
}
