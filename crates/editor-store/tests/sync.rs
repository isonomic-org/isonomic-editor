// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Sync sessions: replicas on one channel end the same, whatever the
//! channel does to their frames.

mod common;

use common::*;
use editor_model::*;
use editor_store::*;

/// A small seeded generator; tests use no other randomness.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        ((self.0 >> 33) as usize) % n
    }
}

struct Member {
    store: Store,
    session: SyncSession,
    inbox: Vec<Vec<u8>>,
    /// Every frame it sent.
    sent: Vec<Vec<u8>>,
    heard: Vec<Incoming>,
}

impl Member {
    fn new(store: Store, budget: usize) -> Self {
        let session = SyncSession::new(&store, budget, 0);
        Self { store, session, inbox: Vec::new(), sent: Vec::new(), heard: Vec::new() }
    }
}

/// How often, in a hundred, the channel loses and repeats a frame, and
/// whether it shuffles them.
#[derive(Clone, Copy)]
struct Wire {
    lose: usize,
    repeat: usize,
    shuffle: bool,
}

const GOOD: Wire = Wire { lose: 0, repeat: 0, shuffle: false };

/// One drawn frame: everyone takes in what arrived, then sends.
fn step(members: &mut [Member], wire: Wire, rng: &mut Rng, now: u64) {
    for i in 0..members.len() {
        let member = &mut members[i];
        let mut inbox = std::mem::take(&mut member.inbox);
        while !inbox.is_empty() {
            let at = if wire.shuffle { rng.below(inbox.len()) } else { 0 };
            let frame = inbox.remove(at);
            let (heard, _) = member.session.receive_into(&mut member.store, &frame, now).unwrap();
            member.heard.extend(heard);
        }
        let frames = member.session.flush(&member.store, now).unwrap();
        member.sent.extend(frames.iter().cloned());
        for frame in frames {
            for (to, other) in members.iter_mut().enumerate().filter(|(to, _)| *to != i) {
                let _ = to;
                if rng.below(100) >= wire.lose {
                    other.inbox.push(frame.clone());
                }
                if rng.below(100) < wire.repeat {
                    other.inbox.push(frame.clone());
                }
            }
        }
    }
}

/// Runs until nobody has anything to send before the next beat.
fn settle(members: &mut [Member], rng: &mut Rng, now: &mut u64) {
    let end = *now + 120_000;
    while *now < end {
        step(members, GOOD, rng, *now);
        let quiet = members.iter().all(|m| {
            m.inbox.is_empty()
                && m.session.state(&m.store) == SyncState::Live
                && m.session.next_flush(&m.store) > *now + 1_000
        });
        let same =
            members.iter().all(|m| m.store.version().len() == members[0].store.version().len());
        if quiet && same && in_step(members) {
            return;
        }
        *now += 100;
    }
    panic!("did not settle");
}

fn in_step(members: &[Member]) -> bool {
    let first = &members[0].store;
    members[1..].iter().all(|m| {
        first.export_since(&m.store.version()).unwrap().len()
            == first.export_since(&first.version()).unwrap().len()
            && m.store.export_since(&first.version()).unwrap().len()
                == m.store.export_since(&m.store.version()).unwrap().len()
    })
}

fn random_edit(store: &mut Store, rng: &mut Rng) {
    let doc = store.snapshot();
    let ids = doc.flat();
    match rng.below(10) {
        0 | 1 => {
            add(store, None, rng.below(doc.root().len() + 1), "new block");
        }
        2 if ids.len() > 3 => {
            let id = ids[rng.below(ids.len())];
            store.apply(&tx(vec![Op::RemoveBlock { id }]), None).unwrap();
        }
        3 => {
            store.undo();
        }
        _ => {
            let id = ids[rng.below(ids.len())];
            let len = text(store, id).len();
            let from = rng.below(len + 1);
            let to = (from + rng.below(3)).min(len);
            store.apply(&tx(vec![replace(id, from..to, "abc")]), None).unwrap();
        }
    }
}

fn party(budget: usize) -> (Vec<Member>, AgentSession) {
    let mut first = Store::new(registry(), 1);
    for i in 0..4 {
        add(&mut first, None, i, "start here");
    }
    let bytes = first.export_snapshot().unwrap();
    let second = Store::open(registry(), 2, &bytes).unwrap();
    let agent = AgentSession::start("helper", &first, 3).unwrap();
    (vec![Member::new(first, budget), Member::new(second, budget)], agent)
}

#[test]
fn two_editors_and_an_agent_end_the_same_on_a_bad_channel() {
    for seed in 0..12 {
        let mut rng = Rng(seed);
        let budget = [1024, 4096, DEFAULT_FRAME_BUDGET][seed as usize % 3];
        let (mut members, mut agent) = party(budget);
        let mut session = SyncSession::new(agent.store(), budget, 0);
        let wire = Wire { lose: 30, repeat: 20, shuffle: true };
        let mut to_agent: Vec<Vec<u8>> = Vec::new();
        let mut now = 0;
        let root = agent.read().root()[0];
        agent.begin_stream(Position::new(root, 0)).unwrap();
        for turn in 0..400 {
            for member in &mut members {
                if turn < 300 && rng.below(4) == 0 {
                    random_edit(&mut member.store, &mut rng);
                }
            }
            if turn < 300 && rng.below(3) == 0 {
                // Refused once its block is gone; then it writes elsewhere.
                if agent.stream("tok ").is_err() {
                    let root = agent.read().root().first().copied();
                    if let Some(root) = root {
                        let _ = agent.begin_stream(Position::new(root, 0));
                    }
                }
            }
            for frame in std::mem::take(&mut to_agent) {
                session.receive_into(agent.store_mut(), &frame, now).unwrap();
            }
            let from = members[0].sent.len();
            let from_second = members[1].sent.len();
            step(&mut members, wire, &mut rng, now);
            for frame in members[0].sent[from..].iter().chain(&members[1].sent[from_second..]) {
                if rng.below(100) >= wire.lose {
                    to_agent.insert(rng.below(to_agent.len() + 1), frame.clone());
                }
            }
            for frame in session.flush(agent.store(), now).unwrap() {
                for member in &mut members {
                    if rng.below(100) >= wire.lose {
                        member.inbox.push(frame.clone());
                    }
                }
            }
            now += 50;
        }
        let agent = Member {
            session,
            inbox: to_agent,
            sent: Vec::new(),
            heard: Vec::new(),
            store: {
                // The agent's store goes on in the same replica.
                let bytes = agent.store().export_snapshot().unwrap();
                Store::open(registry(), 3, &bytes).unwrap()
            },
        };
        members.push(agent);
        settle(&mut members, &mut rng, &mut now);
        for member in &members {
            assert_same(&members[0].store.snapshot(), &member.store.snapshot());
            assert_matches_bytes(&member.store);
        }
        assert!(members[0].sent.iter().all(|frame| frame.len() <= budget), "seed {seed}");
    }
}

#[test]
fn any_frame_budget_gives_the_same_document() {
    let mut whole: Option<Document> = None;
    for budget in [1, 1024, 1025, 3000, 64 << 10, 1 << 20] {
        let mut source = Store::new(registry(), 1);
        for i in 0..40 {
            add(&mut source, None, i, &format!("{i} ").repeat(200));
        }
        let mut members =
            vec![Member::new(source, budget), Member::new(Store::new(registry(), 2), budget)];
        let (mut rng, mut now) = (Rng(1), 0);
        settle(&mut members, &mut rng, &mut now);
        let got = members[1].store.snapshot();
        assert_eq!(got.flat().len(), 40, "budget {budget}");
        assert_same(&got, whole.get_or_insert(got.clone()));
        assert!(members[0].sent.iter().all(|frame| frame.len() <= budget.max(1024)));
    }
}

#[test]
fn a_large_update_goes_a_part_a_flush_and_is_sent_once() {
    let (mut members, _) = party(1024);
    let (mut rng, mut now) = (Rng(1), 0);
    settle(&mut members, &mut rng, &mut now);
    let text: String = (0..20_000).map(|_| char::from(b'a' + rng.below(26) as u8)).collect();
    let id = add(&mut members[0].store, None, 0, &text);
    members[0].sent.clear();
    let mut flushes = 0;
    while members[1].store.snapshot().get(id).is_none() {
        let before = members[0].sent.len();
        step(&mut members, GOOD, &mut rng, now);
        assert!(members[0].sent.len() - before <= 2, "one part, and at most an ack");
        flushes += 1;
        now += 16;
        assert!(flushes < 200);
    }
    assert!(flushes > 10, "spread over flushes: {flushes}");
    settle(&mut members, &mut rng, &mut now);
    let bytes: usize = members[0].sent.iter().map(Vec::len).sum();
    assert!(bytes < 30_000, "sent once: {bytes}");
}

#[test]
fn an_edit_is_not_passed_on_by_those_who_received_it() {
    let (mut members, agent) = party(4096);
    members.push(Member::new(
        Store::open(registry(), 3, &agent.store().export_snapshot().unwrap()).unwrap(),
        4096,
    ));
    let (mut rng, mut now) = (Rng(1), 0);
    settle(&mut members, &mut rng, &mut now);
    members.iter_mut().for_each(|m| m.sent.clear());
    let long = "word ".repeat(300);
    add(&mut members[0].store, None, 0, &long);
    settle(&mut members, &mut rng, &mut now);
    assert!(members[0].sent.iter().map(Vec::len).sum::<usize>() < 2 * long.len());
    for other in &members[1..] {
        assert!(other.sent.iter().map(Vec::len).sum::<usize>() < 500, "acks only");
    }
}

#[test]
fn a_lost_last_update_is_sent_again() {
    let (mut members, _) = party(4096);
    let (mut rng, mut now) = (Rng(1), 0);
    settle(&mut members, &mut rng, &mut now);
    let id = add(&mut members[0].store, None, 0, "lost on the way");
    step(&mut members, Wire { lose: 100, ..GOOD }, &mut rng, now);
    assert!(members[1].inbox.is_empty());
    let due = members[0].session.next_flush(&members[0].store);
    assert!(due > now && due <= now + 1_000);
    now = due;
    step(&mut members, GOOD, &mut rng, now);
    assert_eq!(members[0].session.state(&members[0].store), SyncState::Behind);
    step(&mut members, GOOD, &mut rng, now);
    assert_eq!(text(&members[1].store, id), "lost on the way");
    step(&mut members, GOOD, &mut rng, now);
    assert_eq!(members[0].session.state(&members[0].store), SyncState::Live);
}

#[test]
fn edits_made_apart_meet_when_either_side_says_hello() {
    let (mut members, _) = party(4096);
    add(&mut members[0].store, None, 0, "made alone by one");
    add(&mut members[1].store, None, 0, "made alone by two");
    for member in &mut members {
        member.session = SyncSession::new(&member.store, 4096, 0);
    }
    let (mut rng, mut now) = (Rng(1), 0);
    settle(&mut members, &mut rng, &mut now);
    assert_same(&members[0].store.snapshot(), &members[1].store.snapshot());
    assert_eq!(members[0].store.snapshot().flat().len(), 6);
    assert!(members[0].heard.contains(&Incoming::Hello(2)));
}

#[test]
fn alone_a_session_goes_quiet_and_sends_what_the_channel_lacks() {
    let mut store = Store::new(registry(), 1);
    let empty = store.version();
    add(&mut store, None, 0, "written offline");
    let mut session = SyncSession::new(&store, 4096, 0).since(&empty).unwrap();
    assert_eq!(session.state(&store), SyncState::Connecting);
    let first = session.flush(&store, 0).unwrap();
    assert_eq!(first.len(), 2, "a hello and the update");
    let mut reader = Store::new(registry(), 2);
    let mut other = SyncSession::new(&reader, 4096, 0);
    for frame in &first {
        other.receive_into(&mut reader, frame, 0).unwrap();
    }
    assert_same(&store.snapshot(), &reader.snapshot());

    let (mut now, mut flushes) = (0, 0);
    while now < 600_000 {
        now = session.next_flush(&store).max(now + 1);
        flushes += 1;
        session.flush(&store, now).unwrap();
    }
    assert_eq!(session.state(&store), SyncState::Live);
    assert!(flushes < 100, "{flushes} flushes in ten minutes");
}

#[test]
fn a_silent_peer_is_forgotten_and_catches_up_when_back() {
    let (mut members, _) = party(4096);
    let (mut rng, mut now) = (Rng(1), 0);
    settle(&mut members, &mut rng, &mut now);
    assert_eq!(members[0].session.peers(), [2]);
    assert_eq!(members[0].session.known_versions(), [members[1].store.version()]);
    let mut away = members.pop().unwrap();
    add(&mut members[0].store, None, 0, "while away");
    for _ in 0..70 {
        now += 1_000;
        step(&mut members, GOOD, &mut rng, now);
    }
    assert!(members[0].session.peers().is_empty());
    away.inbox.clear();
    members.push(away);
    settle(&mut members, &mut rng, &mut now);
    assert_same(&members[0].store.snapshot(), &members[1].store.snapshot());
}

#[test]
fn nobody_waits_for_a_peer_that_said_goodbye() {
    let (mut members, _) = party(4096);
    let (mut rng, mut now) = (Rng(1), 0);
    settle(&mut members, &mut rng, &mut now);
    let gone = members.pop().unwrap();
    let rest = &mut members[0];
    for frame in gone.session.goodbye() {
        assert_eq!(rest.session.receive(&frame, now), Some(Incoming::Goodbye(2)));
    }
    assert!(rest.session.peers().is_empty());
    add(&mut rest.store, None, 0, "on my own");
    for _ in 0..50 {
        now += 100;
        step(&mut members, GOOD, &mut rng, now);
        assert_eq!(members[0].session.state(&members[0].store), SyncState::Live);
    }
}

#[test]
fn a_newcomer_gets_a_compacted_document() {
    let (mut members, _) = party(1024);
    members.truncate(1);
    for i in 0..50 {
        add(&mut members[0].store, None, i, "history");
    }
    let cut = members[0].store.checkpoint();
    members[0].store.compact(&cut, &[]).unwrap();
    add(&mut members[0].store, None, 0, "after the cut");
    members[0].session = SyncSession::new(&members[0].store, 1024, 0);
    members.push(Member::new(Store::new(registry(), 2), 1024));
    let (mut rng, mut now) = (Rng(1), 0);
    settle(&mut members, &mut rng, &mut now);
    assert_same(&members[0].store.snapshot(), &members[1].store.snapshot());
}

#[test]
fn presence_and_checkpoints_travel_beside_the_updates() {
    let (mut members, _) = party(1024);
    let (mut rng, mut now) = (Rng(1), 0);
    settle(&mut members, &mut rng, &mut now);
    let at = Position::new(members[0].store.snapshot().root()[0], 2);
    let caret = Selection::Text { anchor: at, head: at };
    let bytes = Presence::encode(&members[0].store, "Ada", 1, Some(&caret));
    let checkpoint = members[0].store.checkpoint();
    members[0].session.send_presence(bytes.clone());
    members[0].session.send_checkpoint(checkpoint.clone());
    members[1].heard.clear();
    settle(&mut members, &mut rng, &mut now);
    assert_eq!(members[1].heard, [Incoming::Checkpoint(checkpoint), Incoming::Presence(bytes)]);
}

#[test]
fn a_caret_arrives_after_the_text_it_is_in() {
    for len in [10, 5_000] {
        let (mut members, _) = party(1024);
        let (mut rng, mut now) = (Rng(1), 0);
        settle(&mut members, &mut rng, &mut now);
        let id = add(&mut members[0].store, None, 0, &"x".repeat(len));
        let at = Position::new(id, len);
        let caret = Selection::Text { anchor: at, head: at };
        let bytes = Presence::encode(&members[0].store, "Ada", 1, Some(&caret));
        members[0].session.send_presence(bytes);
        members[1].heard.clear();
        while members[1].heard.is_empty() {
            step(&mut members, GOOD, &mut rng, now);
            now += 16;
        }
        let Incoming::Presence(bytes) = &members[1].heard[0] else { panic!() };
        let mut seen = Presence::new();
        assert!(seen.receive(&members[1].store, bytes, now));
        assert_eq!(seen.peers(&members[1].store)[0].selection, Some(caret));
    }
}

#[test]
fn damaged_and_hostile_frames_do_no_harm() {
    let (mut members, _) = party(1024);
    let (mut rng, mut now) = (Rng(5), 0);
    settle(&mut members, &mut rng, &mut now);
    add(&mut members[0].store, None, 0, &"some words ".repeat(400));
    settle(&mut members, &mut rng, &mut now);
    let good = members[0].sent.clone();
    let member = &mut members[1];
    let before = member.store.snapshot();
    assert_eq!(member.session.receive(&member.sent[0].clone(), now), None, "its own");
    for _ in 0..5_000 {
        let mut frame = good[rng.below(good.len())].clone();
        for _ in 0..=rng.below(4) {
            let at = rng.below(frame.len());
            frame[at] = rng.below(256) as u8;
        }
        frame.truncate(rng.below(frame.len() * 2).max(1));
        let _ = member.session.receive_into(&mut member.store, &frame, now);
        now += 10;
        let hellos = member.session.flush(&member.store, now).unwrap();
        assert!(hellos.len() < 20);
    }
    assert_same(&before, &member.store.snapshot());
    members.iter_mut().for_each(|m| m.inbox.clear());
    now += 60_000;
    add(&mut members[1].store, None, 0, "still going");
    settle(&mut members, &mut rng, &mut now);
    assert_same(&members[0].store.snapshot(), &members[1].store.snapshot());
}
