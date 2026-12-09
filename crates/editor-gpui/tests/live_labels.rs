// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Live mention labels through a fake host, in a headless window: a
//! mention in view asks the host once for its current label, which is
//! drawn and never written; a denial, a panic or no answer keeps the
//! saved label.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};

use common::{keys, markdown, settle};
use editor_commands::{MOST_LABEL_BYTES, mention_atom};
use editor_gpui::extend::FaultKind;
use editor_gpui::host::{Host, HostFuture, Hosted, MentionHit};
use editor_gpui::{EditorState, EditorView, MOST_LIVE_LABELS, Preset};
use editor_model::{
    BlockDraft, BlockId, IdSource as _, InlineText, Intent, Marks, Op, Position, Transaction, kinds,
};
use ui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};

/// An answer the test gives when it likes, and whether it was dropped.
#[derive(Default)]
struct Slot {
    value: Option<Option<MentionHit>>,
    waker: Option<Waker>,
    dropped: bool,
}

struct Answer(Rc<RefCell<Slot>>);

impl Future for Answer {
    type Output = Option<MentionHit>;

    fn poll(self: Pin<&mut Self>, task: &mut Context<'_>) -> Poll<Self::Output> {
        let mut slot = self.0.borrow_mut();
        match slot.value.take() {
            Some(value) => Poll::Ready(value),
            None => {
                slot.waker = Some(task.waker().clone());
                Poll::Pending
            }
        }
    }
}

impl Drop for Answer {
    fn drop(&mut self) {
        if let Ok(mut slot) = self.0.try_borrow_mut() {
            slot.dropped = true;
        }
    }
}

/// How the fake host answers `mention`.
#[derive(Clone, Copy, Default, PartialEq)]
enum Mode {
    /// When the test gives the answer.
    #[default]
    Later,
    Denies,
    Panics,
}

#[derive(Default)]
struct Fake {
    mode: Mode,
    asked: RefCell<Vec<(String, String)>>,
    slots: RefCell<HashMap<String, Rc<RefCell<Slot>>>>,
}

impl Fake {
    fn asked(&self) -> Vec<(String, String)> {
        self.asked.borrow().clone()
    }

    fn give(&self, id: &str, label: Option<&str>, cx: &mut VisualTestContext) {
        let slot = self.slots.borrow()[id].clone();
        let waker = {
            let mut slot = slot.borrow_mut();
            slot.value = Some(label.map(|label| MentionHit::new("user", id, label)));
            slot.waker.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
        settle(cx);
    }
}

struct Shared(Rc<Fake>);

impl Host for Shared {
    fn mention(&self, kind: &str, id: &str) -> HostFuture<Option<MentionHit>> {
        self.0.asked.borrow_mut().push((kind.to_owned(), id.to_owned()));
        match self.0.mode {
            Mode::Denies => Box::pin(std::future::ready(None)),
            Mode::Panics => panic!("the host fails"),
            Mode::Later => {
                let slot = Rc::new(RefCell::new(Slot::default()));
                self.0.slots.borrow_mut().insert(id.to_owned(), slot.clone());
                Box::pin(Answer(slot))
            }
        }
    }
}

/// One paragraph: plain text, or a mention of a user with its ID and
/// saved label.
enum Piece {
    Text(&'static str),
    User(&'static str, &'static str),
    /// This many mentions, of users `n0`, `n1` and so on.
    Many(usize),
}

/// An editor over a document of `paragraphs`, in a headless window.
fn open_with(
    cx: &mut TestAppContext,
    paragraphs: Vec<Vec<Piece>>,
) -> (Entity<EditorView>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        editor_gpui::init(cx);
    });
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        let registry = Arc::new(editor_blocks::standard_registry());
        let mut store = editor_store::Store::new(registry, 1);
        store.set_normalizer(editor_blocks::normalizer());
        let mut tx = Transaction::new(Intent::Command);
        for (index, pieces) in paragraphs.into_iter().enumerate() {
            let mut block = BlockDraft::new(store.ids().next_id(), kinds::PARAGRAPH);
            for piece in pieces {
                block.text.append(&match piece {
                    Piece::Text(text) => InlineText::plain(text),
                    Piece::User(id, label) => {
                        InlineText::atom(mention_atom("user", id, label), Marks::default())
                    }
                    Piece::Many(count) => {
                        let mut text = InlineText::new();
                        for n in 0..count {
                            let atom = mention_atom("user", &format!("n{n}"), "N");
                            text.append(&InlineText::atom(atom, Marks::default()));
                        }
                        text
                    }
                });
            }
            tx = tx.op(Op::InsertBlock { parent: None, index, block });
        }
        store.apply(&tx, None).unwrap();
        let state = cx.new(|_| EditorState::over(store));
        let view = EditorView::new(state, cx);
        window.focus(&view.focus_handle(cx), cx);
        view
    });
    settle(vcx);
    (view, vcx)
}

fn hosted(view: &Entity<EditorView>, mode: Mode, cx: &mut VisualTestContext) -> Rc<Fake> {
    let fake = Rc::new(Fake { mode, ..Fake::default() });
    let host = Hosted::new(Shared(fake.clone()));
    view.update(cx, |view, cx| view.set_host(Some(host), cx));
    settle(cx);
    fake
}

fn rows(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<BlockId> {
    view.read_with(cx, |view, cx| view.state().read(cx).snapshot().flat())
}

fn drawn(view: &Entity<EditorView>, block: BlockId, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |view, cx| view.drawn_text(block, cx)).unwrap()
}

/// How far the end of `block`'s first line was drawn from its start.
fn width(view: &Entity<EditorView>, block: BlockId, cx: &mut VisualTestContext) -> f32 {
    let end = view.read_with(cx, |view, cx| {
        view.state().read(cx).snapshot().get(block).unwrap().content.len()
    });
    let point = |at| view.read_with(cx, |view, _| view.caret_point(Position::new(block, at)));
    let (start, end) = (point(0).unwrap(), point(end).unwrap());
    f32::from(end.x - start.x)
}

fn nodes(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> usize {
    view.read_with(cx, |view, _| view.projection_counts().nodes)
}

fn user(id: &str) -> (String, String) {
    ("user".to_owned(), id.to_owned())
}

#[ui::test]
fn an_answer_is_drawn_and_never_written(cx: &mut TestAppContext) {
    let (view, cx) = open_with(cx, vec![vec![Piece::Text("Hi "), Piece::User("u1", "Ada")]]);
    let first = rows(&view, cx)[0];
    let fake = hosted(&view, Mode::Later, cx);
    assert_eq!(fake.asked(), [user("u1")]);
    assert_eq!(drawn(&view, first, cx), "Hi @Ada", "the saved label while it is asked");
    let saved = width(&view, first, cx);

    let revision = view.read_with(cx, |view, cx| view.state().read(cx).snapshot().revision());
    fake.give("u1", Some("Ada Lovelace"), cx);
    assert_eq!(drawn(&view, first, cx), "Hi @Ada Lovelace");
    assert!(width(&view, first, cx) > saved, "the longer label is drawn");
    // The caret still has a place at every boundary of the text.
    let text = view.read_with(cx, |view, cx| {
        view.state().read(cx).snapshot().get(first).unwrap().content.text().to_owned()
    });
    assert_eq!(view.read_with(cx, |view, _| view.drawn_len(first)), Some(text.len()));
    let boundaries = (0..=text.len()).filter(|at| editor_model::is_grapheme_boundary(&text, *at));
    for at in boundaries {
        let found = view.read_with(cx, |view, cx| {
            let point = view.caret_point(Position::new(first, at))?;
            view.position_at(point, cx)
        });
        assert_eq!(found.map(|p| (p.block, p.offset)), Some((first, at)), "at {at}");
    }
    // The document keeps the saved label, for exports and other editors.
    assert_eq!(markdown(&view, cx), "Hi @Ada\n");
    let html =
        view.read_with(cx, |view, cx| editor_formats::to_html(&view.state().read(cx).snapshot()));
    assert!(html.contains("@Ada") && !html.contains("Lovelace"), "{html}");
    let now = view.read_with(cx, |view, cx| view.state().read(cx).snapshot().revision());
    assert_eq!(now, revision, "nothing is written");

    // Without the host, the saved label is drawn again.
    view.update(cx, |view, cx| view.set_host(None, cx));
    settle(cx);
    assert_eq!(drawn(&view, first, cx), "Hi @Ada");
    assert_eq!(width(&view, first, cx), saved);
}

#[ui::test]
fn a_long_or_empty_answer_is_held_to_the_limit(cx: &mut TestAppContext) {
    let long: &'static str = "i".repeat(2049).leak();
    let paragraphs = vec![
        vec![Piece::User("u1", "Ada")],
        vec![Piece::User("u2", "Bea")],
        vec![Piece::User(long, "Long"), Piece::User("", "Empty")],
    ];
    let (view, cx) = open_with(cx, paragraphs);
    let ids = rows(&view, cx);
    let fake = hosted(&view, Mode::Later, cx);
    assert_eq!(fake.asked(), [user("u1"), user("u2")], "an ID past its limit is not asked");
    fake.give("u1", Some(&"é".repeat(MOST_LABEL_BYTES)), cx);
    assert_eq!(drawn(&view, ids[0], cx).len(), 1 + MOST_LABEL_BYTES);
    fake.give("u2", Some(""), cx);
    assert_eq!(drawn(&view, ids[1], cx), "@Bea", "an empty label keeps the saved one");
}

#[ui::test]
fn each_mention_is_asked_once_and_only_its_rows_are_made_again(cx: &mut TestAppContext) {
    let paragraphs = vec![
        vec![Piece::User("u1", "Ada"), Piece::Text(" and "), Piece::User("u1", "Ada")],
        vec![Piece::User("u2", "Bea")],
        vec![Piece::Text("Plain")],
        vec![Piece::User("u1", "Ada"), Piece::User("u2", "Bea")],
    ];
    let (view, cx) = open_with(cx, paragraphs);
    let ids = rows(&view, cx);
    let fake = hosted(&view, Mode::Later, cx);
    assert_eq!(fake.asked(), [user("u1"), user("u2")]);

    let before = nodes(&view, cx);
    fake.give("u1", Some("Ada L."), cx);
    assert_eq!(nodes(&view, cx) - before, 2, "the two rows that hold u1");
    assert_eq!(drawn(&view, ids[0], cx), "@Ada L. and @Ada L.");
    assert_eq!(drawn(&view, ids[1], cx), "@Bea");
    assert_eq!(drawn(&view, ids[3], cx), "@Ada L.@Bea");

    // More frames and edits ask nothing again.
    keys(cx, "document-end");
    cx.simulate_input("!");
    settle(cx);
    assert_eq!(fake.asked(), [user("u1"), user("u2")]);
}

#[ui::test]
fn a_denial_keeps_the_saved_label_and_draws_nothing_again(cx: &mut TestAppContext) {
    let (view, cx) = open_with(cx, vec![vec![Piece::User("u1", "Ada")], vec![Piece::Text("x")]]);
    let first = rows(&view, cx)[0];
    let made = nodes(&view, cx);
    let fake = hosted(&view, Mode::Denies, cx);
    assert_eq!(fake.asked(), [user("u1")]);
    assert_eq!(drawn(&view, first, cx), "@Ada");
    assert_eq!(nodes(&view, cx), made, "a denial makes no row again");
    keys(cx, "document-end");
    assert_eq!(fake.asked(), [user("u1")], "asked once");
}

#[ui::test]
fn a_panicking_host_keeps_the_saved_label_and_is_a_fault(cx: &mut TestAppContext) {
    let (view, cx) = open_with(cx, vec![vec![Piece::User("u1", "Ada")]]);
    let first = rows(&view, cx)[0];
    let fake = hosted(&view, Mode::Panics, cx);
    assert_eq!(drawn(&view, first, cx), "@Ada");
    let faults = view.read_with(cx, |view, _| view.faults());
    assert_eq!((faults.len(), faults[0].fault), (1, FaultKind::Host));
    keys(cx, "document-end");
    assert_eq!(fake.asked(), [user("u1")], "asked once");
}

#[ui::test]
fn no_answer_keeps_the_saved_label_until_the_host_goes(cx: &mut TestAppContext) {
    let (view, cx) = open_with(cx, vec![vec![Piece::User("u1", "Ada")]]);
    let first = rows(&view, cx)[0];
    let fake = hosted(&view, Mode::Later, cx);
    for _ in 0..3 {
        cx.run_until_parked();
        settle(cx);
    }
    assert_eq!(drawn(&view, first, cx), "@Ada");
    assert_eq!(fake.asked(), [user("u1")]);
    let slot = fake.slots.borrow()["u1"].clone();
    assert!(!slot.borrow().dropped);

    // Another host drops the question, and is asked itself.
    let other = hosted(&view, Mode::Later, cx);
    assert!(slot.borrow().dropped, "the question is dropped with its host");
    assert_eq!(other.asked(), [user("u1")]);
    other.give("u1", Some("Ada B."), cx);
    assert_eq!(drawn(&view, first, cx), "@Ada B.");
    // A late answer from the old host is not kept.
    fake.give("u1", Some("Old"), cx);
    assert_eq!(drawn(&view, first, cx), "@Ada B.");
}

#[ui::test]
fn a_mention_is_asked_when_it_comes_into_view(cx: &mut TestAppContext) {
    let mut paragraphs: Vec<Vec<Piece>> = (0..300).map(|_| vec![Piece::Text("Row")]).collect();
    paragraphs.push(vec![Piece::Text("Last "), Piece::User("u9", "Ida")]);
    let (view, cx) = open_with(cx, paragraphs);
    let last = *rows(&view, cx).last().unwrap();
    let fake = hosted(&view, Mode::Later, cx);
    assert!(view.read_with(cx, |view, _| view.drawn_len(last)).is_none(), "not in view");
    assert!(fake.asked().is_empty(), "a mention out of view is not asked");

    keys(cx, "document-end");
    settle(cx);
    assert!(view.read_with(cx, |view, _| view.drawn_len(last)).is_some(), "in view");
    assert_eq!(fake.asked(), [user("u9")]);
    fake.give("u9", Some("Ida N."), cx);
    assert_eq!(drawn(&view, last, cx), "Last @Ida N.");
}

#[ui::test]
fn an_editor_asks_about_so_many_mentions_and_no_more(cx: &mut TestAppContext) {
    let (view, cx) = open_with(cx, vec![vec![Piece::Many(MOST_LIVE_LABELS + 8)]]);
    let first = rows(&view, cx)[0];
    let fake = hosted(&view, Mode::Denies, cx);
    assert_eq!(fake.asked().len(), MOST_LIVE_LABELS);
    keys(cx, "document-end");
    assert_eq!(fake.asked().len(), MOST_LIVE_LABELS, "past it, saved labels are drawn");
    assert!(drawn(&view, first, cx).starts_with("@N@N"));
}

#[ui::test]
fn a_read_only_editor_asks_too(cx: &mut TestAppContext) {
    let (view, cx) = open_with(cx, vec![vec![Piece::User("u1", "Ada")]]);
    let first = rows(&view, cx)[0];
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.set_preset(Preset::ReadOnly, cx))
    });
    settle(cx);
    let fake = hosted(&view, Mode::Later, cx);
    assert_eq!(fake.asked(), [user("u1")]);
    fake.give("u1", Some("Ada L."), cx);
    assert_eq!(drawn(&view, first, cx), "@Ada L.");
}
