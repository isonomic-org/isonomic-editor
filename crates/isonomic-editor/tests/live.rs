// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Live editing through the embedding surface: editors and an agent on
//! one channel, in process and over a channel that loses frames.

extern crate ui as gpui;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use isonomic_editor::live::{Link, LinkState, LocalChannel, Transport};
use isonomic_editor::model::{Position, Selection, kinds};
use isonomic_editor::{Command, Editor, Options};
use ui::TestAppContext;

fn start(cx: &mut TestAppContext, markdown: &str) -> Editor {
    cx.update(isonomic_editor::init);
    cx.update(|cx| Editor::from_markdown(markdown, Options::new(1), cx))
}

/// A second editor of the same document.
fn second(cx: &mut TestAppContext, first: &Editor, replica: u64) -> Editor {
    let bytes = cx.read(|cx| first.save(cx)).unwrap();
    cx.update(|cx| Editor::open(&bytes, Options::new(replica), cx)).unwrap()
}

fn pass(cx: &mut TestAppContext, millis: u64) {
    for _ in 0..millis.div_ceil(20) {
        cx.executor().advance_clock(Duration::from_millis(20));
        cx.run_until_parked();
    }
}

fn md(cx: &mut TestAppContext, editor: &Editor) -> String {
    cx.read(|cx| editor.markdown(cx))
}

fn caret(at: Position) -> Selection {
    Selection::Text { anchor: at, head: at }
}

fn state(cx: &mut TestAppContext, link: &Link) -> LinkState {
    cx.read(|cx| link.state(cx))
}

#[ui::test]
fn two_editors_follow_each_other_with_carets(cx: &mut TestAppContext) {
    let a = start(cx, "hello world\n");
    let b = second(cx, &a, 2);
    let channel = LocalChannel::new();
    let one = cx.update(|cx| channel.join(&a, "Ada", cx));
    let two = cx.update(|cx| channel.join(&b, "Ben", cx));
    assert_eq!(state(cx, &one), LinkState::Connecting);
    pass(cx, 100);
    assert_eq!((state(cx, &one), state(cx, &two)), (LinkState::Live, LinkState::Live));

    let block = cx.read(|cx| a.document(cx).flat()[0]);
    cx.update(|cx| {
        a.select(caret(Position::new(block, 5)), cx);
        a.run(Command::InsertText(", big".into()), cx);
    });
    pass(cx, 60);
    assert_eq!(md(cx, &b), "hello, big world\n");
    let peers = cx.read(|cx| b.peers(cx));
    assert_eq!((peers.len(), peers[0].name.as_str()), (1, "Ada"));
    assert_eq!(peers[0].selection, Some(caret(Position::new(block, 10))));

    // Each side takes back only its own.
    cx.update(|cx| {
        b.select(caret(Position::new(block, 0)), cx);
        b.run(Command::InsertText("Oh, ".into()), cx);
    });
    pass(cx, 60);
    assert_eq!(md(cx, &a), "Oh, hello, big world\n");
    cx.update(|cx| a.run(Command::Undo, cx));
    pass(cx, 60);
    assert_eq!(md(cx, &b), "Oh, hello world\n");
    assert_eq!(md(cx, &a), md(cx, &b));
}

#[ui::test]
fn an_empty_editor_fills_through_small_frames(cx: &mut TestAppContext) {
    let long = "A line of text to send.\n\n".repeat(300);
    let a = start(cx, &long);
    let b = cx.update(|cx| Editor::new(Options::new(2), cx));
    let channel = LocalChannel::new().frame_budget(1024);
    let _one = cx.update(|cx| channel.join(&a, "Ada", cx));
    let two = cx.update(|cx| channel.join(&b, "Ben", cx));
    pass(cx, 5_000);
    assert_eq!(state(cx, &two), LinkState::Live);
    assert_eq!(cx.read(|cx| b.json(cx)), cx.read(|cx| a.json(cx)));
}

#[ui::test]
fn leaving_takes_the_caret_away_and_a_new_link_catches_up(cx: &mut TestAppContext) {
    let a = start(cx, "start\n");
    let b = second(cx, &a, 2);
    let channel = LocalChannel::new();
    let one = cx.update(|cx| channel.join(&a, "Ada", cx));
    let two = cx.update(|cx| channel.join(&b, "Ben", cx));
    let heard = Rc::new(RefCell::new(Vec::new()));
    let seen = heard.clone();
    let _told = cx.update(|cx| two.subscribe(cx, move |state, _| seen.borrow_mut().push(state)));
    pass(cx, 100);
    assert!(cx.read(|cx| a.peers(cx))[0].selection.is_some());

    // The last edit goes though the link closes at once.
    cx.update(|cx| {
        b.run(Command::InsertText("last ".into()), cx);
        two.close(cx);
    });
    cx.run_until_parked();
    assert_eq!(md(cx, &a), "last start\n");
    assert!(cx.read(|cx| a.peers(cx)).is_empty());
    assert!(cx.read(|cx| b.peers(cx)).is_empty());
    assert_eq!(*heard.borrow(), [LinkState::Live, LinkState::Closed]);

    cx.update(|cx| a.run(Command::InsertText("meanwhile ".into()), cx));
    cx.update(|cx| b.run(Command::InsertText("apart ".into()), cx));
    pass(cx, 3_000);
    assert_ne!(md(cx, &a), md(cx, &b));
    assert_eq!(state(cx, &one), LinkState::Live, "nobody is waited for");
    let again = cx.update(|cx| channel.join(&b, "Ben", cx));
    pass(cx, 200);
    assert_eq!(md(cx, &a), md(cx, &b));
    assert!(md(cx, &a).contains("meanwhile") && md(cx, &a).contains("apart"));
    assert!(cx.read(|cx| a.peers(cx))[0].selection.is_some(), "shown again");

    // Dropping the handle leaves too.
    drop(again);
    cx.update(|_| {});
    cx.run_until_parked();
    assert!(cx.read(|cx| a.peers(cx)).is_empty());
}

#[ui::test]
fn an_agent_writes_while_people_type(cx: &mut TestAppContext) {
    let a = start(cx, "Title\n");
    let b = second(cx, &a, 2);
    let channel = LocalChannel::new();
    let agent = cx.update(|cx| a.agent("Helper", 3, cx)).unwrap();
    let _links = cx.update(|cx| {
        [channel.join(&a, "Ada", cx), channel.join(&b, "Ben", cx), channel.join_agent(&agent, cx)]
    });
    pass(cx, 100);
    let title = cx.read(|cx| a.document(cx).flat()[0]);
    let block = cx.update(|cx| agent.insert_after(Some(title), kinds::PARAGRAPH, "", cx)).unwrap();
    cx.update(|cx| agent.begin(Position::new(block, 0), cx)).unwrap();
    for word in ["One ", "two ", "three"] {
        cx.update(|cx| agent.write(word, cx)).unwrap();
        cx.update(|cx| b.run(Command::InsertText("!".into()), cx));
        pass(cx, 40);
    }
    assert_eq!(md(cx, &a), "!!!Title\n\nOne two three\n");
    let helper = cx.read(|cx| a.peers(cx)).into_iter().find(|p| p.name == "Helper").unwrap();
    assert_eq!(helper.selection, Some(caret(Position::new(block, 13))));
    assert!(!cx.read(|cx| a.can_undo(cx)), "nothing here is Ada's to undo");

    cx.update(|cx| agent.finish(cx));
    assert!(cx.update(|cx| agent.undo(cx)), "what it wrote");
    assert_eq!(cx.read(|cx| agent.document(cx).flat().len()), 2);
    assert!(cx.update(|cx| agent.undo(cx)), "the block");
    pass(cx, 60);
    assert_eq!(md(cx, &b), "!!!Title\n");
    assert!(cx.update(|cx| agent.write("more", cx)).is_err(), "nothing begun");
    let gone = cx.update(|cx| agent.insert_after(Some(block), kinds::PARAGRAPH, "", cx));
    assert!(gone.is_err(), "beside a block that is gone");
    assert_eq!(cx.read(|cx| agent.markdown(cx)).lines().next(), Some("!!!Title"));
}

#[ui::test]
fn another_document_in_the_editor_joins_anew(cx: &mut TestAppContext) {
    let a = start(cx, "one\n");
    let b = second(cx, &a, 2);
    let channel = LocalChannel::new();
    let _links = cx.update(|cx| [channel.join(&a, "Ada", cx), channel.join(&b, "Ben", cx)]);
    let bytes = cx.read(|cx| b.save(cx)).unwrap();
    pass(cx, 100);
    cx.update(|cx| a.run(Command::InsertText("newer ".into()), cx));
    pass(cx, 100);
    cx.update(|cx| b.load(&bytes, 7, cx)).unwrap();
    pass(cx, 200);
    assert_eq!(md(cx, &b), "newer one\n");
    let shown: Vec<u64> = cx.read(|cx| a.peers(cx)).iter().map(|p| p.replica).collect();
    assert_eq!(shown, [7], "Ben once, under the new number");
    cx.update(|cx| b.run(Command::InsertText("and ".into()), cx));
    pass(cx, 100);
    assert_eq!(md(cx, &a), md(cx, &b));
}

/// Loses two frames in three, by a seeded draw, and holds the rest until the
/// test hands them on.
#[derive(Clone, Default)]
struct Lossy(Rc<RefCell<Wire>>);

#[derive(Default)]
struct Wire {
    seed: u64,
    sent: usize,
    kept: Vec<Vec<u8>>,
}

impl Transport for Lossy {
    fn send(&self, frame: Vec<u8>) {
        let mut wire = self.0.borrow_mut();
        wire.sent += 1;
        wire.seed = wire.seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        if (wire.seed >> 33).is_multiple_of(3) {
            wire.kept.push(frame);
        }
    }
}

#[ui::test]
fn a_channel_that_loses_frames_ends_in_step(cx: &mut TestAppContext) {
    for seed in 0..8 {
        lossy(cx, seed);
    }
}

fn lossy(cx: &mut TestAppContext, seed: u64) {
    let a = start(cx, "lossy\n");
    let b = second(cx, &a, 2);
    let (to_b, to_a) = (Lossy::default(), Lossy::default());
    (to_b.0.borrow_mut().seed, to_a.0.borrow_mut().seed) = (seed, seed + 100);
    let one = cx.update(|cx| a.link(to_b.clone(), "Ada", cx));
    let two = cx.update(|cx| b.link(to_a.clone(), "Ben", cx));
    for turn in 0..3_000 {
        if turn % 50 == 0 && turn < 1_000 {
            let editor = if turn % 100 == 0 { &a } else { &b };
            cx.update(|cx| editor.run(Command::InsertText(format!("{turn} ")), cx));
        }
        for (wire, link) in [(&to_b, &two), (&to_a, &one)] {
            for frame in std::mem::take(&mut wire.0.borrow_mut().kept) {
                cx.update(|cx| link.receive(&frame, cx));
            }
        }
        pass(cx, 20);
    }
    assert_eq!(md(cx, &a), md(cx, &b));
    for turn in 0..20 {
        assert!(md(cx, &a).contains(&format!("{} ", turn * 50)));
    }
    let sent = to_b.0.borrow().sent;
    pass(cx, 60_000);
    assert!(to_b.0.borrow().sent - sent < 60, "quiet when nothing happens");
}
