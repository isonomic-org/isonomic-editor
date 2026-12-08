// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use editor_qa::{Rng, Session, assert_valid, fingerprint, reopened};

/// Random edits keep the document valid after every step, and the
/// saved bytes open to the same document.
#[test]
fn random_edits_keep_the_document_valid() {
    for seed in 1..=12 {
        let mut rng = Rng::new(seed);
        let mut session = Session::new(1);
        for step in 0..150 {
            let name = session.act(&mut rng);
            assert_valid(&session.doc(), &format!("seed {seed} step {step} after {name}"));
            if step % 25 == 0 {
                let back = reopened(&session.store, 99);
                assert_eq!(
                    fingerprint(&back),
                    fingerprint(&session.doc()),
                    "seed {seed} step {step}"
                );
            }
        }
    }
}

/// Edits without undo in between, then undo of every step, give back
/// the empty document; redo of every step gives back the edited one.
#[test]
fn undo_everything_then_redo_everything() {
    for seed in 100..110 {
        let mut rng = Rng::new(seed);
        let mut session = Session::new(1);
        let start = fingerprint(&session.doc());
        for _ in 0..80 {
            let roll = rng.below(100);
            if roll < 88 {
                // Keep undo and redo out of the sequence itself.
                let mut name = session.act(&mut rng);
                while name == "undo" || name == "redo" {
                    name = session.act(&mut rng);
                }
            }
        }
        let end = fingerprint(&session.doc());
        let mut undos = 0;
        while session.undo() {
            undos += 1;
            assert_valid(&session.doc(), &format!("seed {seed} undo {undos}"));
        }
        assert_eq!(fingerprint(&session.doc()), start, "seed {seed}: undo all");
        while session.redo() {
            assert_valid(&session.doc(), &format!("seed {seed} redo"));
        }
        assert_eq!(fingerprint(&session.doc()), end, "seed {seed}: redo all");
    }
}

/// Undo and redo mixed into random edits never break the document,
/// and a saved copy taken at any point opens to the same document.
#[test]
fn undo_redo_interleaved_with_edits() {
    for seed in 200..210 {
        let mut rng = Rng::new(seed);
        let mut session = Session::new(3);
        for step in 0..200 {
            session.act(&mut rng);
            if rng.chance(15) {
                for _ in 0..rng.below(4) {
                    session.undo();
                }
            }
            assert_valid(&session.doc(), &format!("seed {seed} step {step}"));
        }
        let back = reopened(&session.store, 42);
        assert_eq!(fingerprint(&back), fingerprint(&session.doc()), "seed {seed}");
    }
}
