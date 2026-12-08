// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use editor_qa::{Rng, Session, assert_valid, fingerprint, reopened, sync, sync_all};

fn converge(seed: u64, replicas: usize, rounds: usize) {
    let mut rng = Rng::new(seed);
    let first = Session::new(1);
    let mut sessions: Vec<Session> = (0..replicas)
        .map(|n| if n == 0 { first.join(1) } else { first.join(n as u64 + 1) })
        .collect();
    for round in 0..rounds {
        let who = rng.below(replicas);
        let name = sessions[who].act(&mut rng);
        assert_valid(&sessions[who].doc(), &format!("seed {seed} round {round} {name}"));
        if rng.chance(20) {
            let a = rng.below(replicas);
            let b = (a + 1 + rng.below(replicas - 1)) % replicas;
            let (low, high) = (a.min(b), a.max(b));
            let (left, right) = sessions.split_at_mut(high);
            sync(&mut left[low], &mut right[0]);
            assert_valid(&left[low].doc(), &format!("seed {seed} round {round} after sync"));
            assert_valid(&right[0].doc(), &format!("seed {seed} round {round} after sync"));
        }
    }
    sync_all(&mut sessions);
    let expected = fingerprint(&sessions[0].doc());
    for (n, session) in sessions.iter().enumerate() {
        assert_valid(&session.doc(), &format!("seed {seed} replica {n} at the end"));
        assert_eq!(fingerprint(&session.doc()), expected, "seed {seed}: replica {n} differs");
        assert_eq!(fingerprint(&reopened(&session.store, 77)), expected, "seed {seed}: reopened");
    }
}

#[test]
fn two_replicas_converge() {
    for seed in 1..=10 {
        converge(seed, 2, 120);
    }
}

#[test]
fn three_replicas_converge() {
    for seed in 50..=57 {
        converge(seed, 3, 150);
    }
}

/// Replicas that never sync until the end, each with long runs of
/// structure edits, still converge.
#[test]
fn long_partitions_converge() {
    for seed in 300..=303 {
        let mut rng = Rng::new(seed);
        let first = Session::new(1);
        let mut sessions = vec![first.join(1), first.join(2), first.join(3)];
        for session in &mut sessions {
            for _ in 0..60 {
                session.act(&mut rng);
            }
        }
        sync_all(&mut sessions);
        let expected = fingerprint(&sessions[0].doc());
        for (n, session) in sessions.iter().enumerate() {
            assert_valid(&session.doc(), &format!("seed {seed} replica {n}"));
            assert_eq!(fingerprint(&session.doc()), expected, "seed {seed}: replica {n}");
        }
    }
}
