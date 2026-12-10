// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dates and page links with a fake host: the menu's own dates come
//! first among the dates, a host's dates are drawn from their date, a
//! page link shows its live label and opens through the host, and
//! damaged dates draw as mentions without a panic.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use common::{blocks, keys, markdown, open, settle, type_text};
use editor_commands::mention_atom;
use editor_gpui::extend::{BlockViews, FixedCalendar};
use editor_gpui::host::{Host, HostFuture, Hosted, MentionHit};
use editor_gpui::{EditorState, EditorView};
use editor_model::{
    Atom, BlockDraft, Date, IdSource as _, InlineText, Intent, Marks, Op, Position, PropValue,
    Transaction, kinds,
};
use ui::{App, AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

#[derive(Default)]
struct Fake {
    asked: RefCell<Vec<(String, String)>>,
    opened: RefCell<Vec<(String, String)>>,
}

struct Shared(Rc<Fake>);

impl Host for Shared {
    fn search_mentions(&self, kind: &str, _: &str) -> HostFuture<Vec<MentionHit>> {
        let hits = match kind {
            "user" => vec![MentionHit::new("user", "u1", "Ada")],
            "page" => vec![MentionHit::new("page", "p1", "Roadmap")],
            "date" => vec![
                // The same day as the menu's own Today: shown once.
                MentionHit::new("date", "2026-12-09", "Today, from the host"),
                MentionHit::new("date", "2026-12-24", "Christmas Eve"),
                MentionHit::new("date", "q3", "Q3"),
            ],
            _ => vec![],
        };
        Box::pin(std::future::ready(hits))
    }

    fn mention(&self, kind: &str, id: &str) -> HostFuture<Option<MentionHit>> {
        self.0.asked.borrow_mut().push((kind.to_owned(), id.to_owned()));
        let live = (id == "p1").then(|| MentionHit::new(kind, id, "Roadmap 2027"));
        Box::pin(std::future::ready(live))
    }

    fn open_mention(&self, kind: &str, id: &str, _: &mut App) -> bool {
        self.0.opened.borrow_mut().push((kind.to_owned(), id.to_owned()));
        true
    }
}

fn hosted(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Rc<Fake> {
    let fake = Rc::new(Fake::default());
    let calendar = FixedCalendar::new(Date::day(2026, 12, 9).unwrap());
    let views = BlockViews::default().with_calendar(Rc::new(calendar));
    view.update(cx, |view, cx| {
        view.set_views(views, cx);
        view.set_host(Some(Hosted::new(Shared(fake.clone()))), cx);
    });
    settle(cx);
    fake
}

fn menu(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<(String, String)> {
    view.read_with(cx, |view, cx| {
        let hits = view.state().read(cx).mention_menu().map(|m| m.hits.clone()).unwrap_or_default();
        hits.into_iter().map(|hit| (hit.kind, hit.label)).collect()
    })
}

fn drawn(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> String {
    let first = blocks(view, cx)[0];
    view.read_with(cx, |view, cx| view.drawn_text(first, cx)).unwrap()
}

/// Chooses hit `index` of the menu `@` opens, after `text`.
fn choose(index: usize, cx: &mut VisualTestContext) {
    type_text(cx, " @");
    keys(cx, &"down ".repeat(index));
    keys(cx, "enter");
}

#[ui::test]
fn the_menus_dates_come_first_and_a_hosts_date_draws_from_its_date(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "x\n");
    let fake = hosted(&view, cx);
    keys(cx, "document-end");
    type_text(cx, " @");
    let shown: Vec<(String, String)> = menu(&view, cx);
    let expected = [
        ("user", "Ada"),
        ("page", "Roadmap"),
        ("date", "9 Dec 2026"),
        ("date", "10 Dec 2026"),
        ("date", "8 Dec 2026"),
        ("date", "Christmas Eve"),
        ("date", "Q3"),
    ];
    let expected: Vec<(String, String)> =
        expected.iter().map(|(k, l)| ((*k).to_owned(), (*l).to_owned())).collect();
    assert_eq!(shown, expected);
    keys(cx, "escape backspace backspace");

    choose(5, cx);
    choose(6, cx);
    assert_eq!(drawn(&view, cx), "x 24 Dec 2026  @Q3 ");
    assert_eq!(markdown(&view, cx), "x @2026-12-24  @Q3\n");
    // A date is drawn from its date; the host is asked only of others.
    assert_eq!(*fake.asked.borrow(), [("date".to_owned(), "q3".to_owned())]);
}

#[ui::test]
fn a_page_link_shows_its_live_label_and_opens_through_the_host(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "See\n");
    let fake = hosted(&view, cx);
    keys(cx, "document-end");
    choose(1, cx);
    assert_eq!(drawn(&view, cx), "See @Roadmap 2027 ");
    assert_eq!(markdown(&view, cx), "See @Roadmap\n", "the saved label is written");
    choose(2, cx);
    let first = blocks(&view, cx)[0];
    for (at, opened) in [(4, ("page", "p1")), (9, ("date", "2026-12-09"))] {
        let caret = view.read_with(cx, |view, _| view.caret_point(Position::new(first, at)));
        let on = caret.unwrap() + point(px(4.), px(4.));
        cx.simulate_click(on, Modifiers::none());
        settle(cx);
        let last = fake.opened.borrow().last().cloned();
        assert_eq!(last, Some((opened.0.to_owned(), opened.1.to_owned())));
    }
}

#[ui::test]
fn damaged_dates_draw_as_mentions_without_a_panic(cx: &mut TestAppContext) {
    let text = |s: &str| PropValue::Text(s.to_owned());
    let mut atoms = vec![
        mention_atom("date", "someday", "Someday"),
        mention_atom("date", "2026-02-30", "Never"),
        editor_model::date_atom(Date::day(2026, 1, 2).unwrap()),
        Atom { kind: "mention".into(), attrs: Default::default() },
    ];
    let mut odd = mention_atom("date", "x", "Odd");
    odd.attrs.insert("id".into(), PropValue::Int(7));
    odd.attrs.insert("kind".into(), text("date"));
    atoms.push(odd);
    cx.update(|cx| {
        ui::init(cx);
        editor_gpui::init(cx);
    });
    let (view, cx) = cx.add_window_view(move |_, cx| {
        let registry = Arc::new(editor_blocks::standard_registry());
        let mut store = editor_store::Store::new(registry, 1);
        store.set_normalizer(editor_blocks::normalizer());
        let mut block = BlockDraft::new(store.ids().next_id(), kinds::PARAGRAPH);
        for atom in atoms {
            block.text.append(&InlineText::atom(atom, Marks::default()));
        }
        let tx =
            Transaction::new(Intent::Command).op(Op::InsertBlock { parent: None, index: 0, block });
        store.apply(&tx, None).unwrap();
        EditorView::new(cx.new(|_| EditorState::over(store)), cx)
    });
    settle(cx);
    assert_eq!(drawn(&view, cx), "@Someday@Never2 Jan 2026mentionmention");
    assert_eq!(markdown(&view, cx), "@Someday@Never@2026-01-02@mention@Odd\n");
    let html =
        view.read_with(cx, |view, cx| editor_formats::to_html(&view.state().read(cx).snapshot()));
    assert!(html.contains("<time datetime=\"2026-01-02\">2 Jan 2026</time>"), "{html}");
}

/// Searches the test answers when it likes, or never.
type Held = Rc<RefCell<(Option<Vec<MentionHit>>, Option<std::task::Waker>)>>;

#[derive(Default)]
struct Slow(RefCell<Vec<(String, Held)>>);

struct SlowHost(Rc<Slow>);

impl Host for SlowHost {
    fn search_mentions(&self, kind: &str, _: &str) -> HostFuture<Vec<MentionHit>> {
        let held: Held = Rc::default();
        self.0.0.borrow_mut().push((kind.to_owned(), held.clone()));
        Box::pin(std::future::poll_fn(move |task| {
            let mut held = held.borrow_mut();
            match held.0.take() {
                Some(hits) => std::task::Poll::Ready(hits),
                None => {
                    held.1 = Some(task.waker().clone());
                    std::task::Poll::Pending
                }
            }
        }))
    }
}

fn slow(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Rc<Slow> {
    let slow = Rc::new(Slow::default());
    let calendar = FixedCalendar::new(Date::day(2026, 12, 9).unwrap());
    let views = BlockViews::default().with_calendar(Rc::new(calendar));
    view.update(cx, |view, cx| {
        view.set_views(views, cx);
        view.set_host(Some(Hosted::new(SlowHost(slow.clone()))), cx);
    });
    settle(cx);
    slow
}

fn answer(slow: &Slow, cx: &mut VisualTestContext) {
    let held: Vec<(String, Held)> = slow.0.borrow().clone();
    for (kind, held) in held {
        let hits = match kind.as_str() {
            "user" => vec![MentionHit::new("user", "u1", "Ada")],
            "date" => vec![MentionHit::new("date", "2026-12-10", "Tomorrow, again")],
            _ => vec![],
        };
        let waker = {
            let mut held = held.borrow_mut();
            held.0 = Some(hits);
            held.1.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }
    settle(cx);
}

#[ui::test]
fn the_menus_dates_do_not_wait_for_the_host(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "x\n");
    let slow = slow(&view, cx);
    keys(cx, "document-end");
    type_text(cx, " @");
    let labels = |cx: &mut VisualTestContext| -> Vec<String> {
        menu(&view, cx).into_iter().map(|(_, label)| label).collect()
    };
    assert_eq!(labels(cx), ["9 Dec 2026", "10 Dec 2026", "8 Dec 2026"], "at once");
    // The person moves to Tomorrow; the host's answer keeps it chosen
    // and shows the host's Tomorrow only as the menu's.
    keys(cx, "down");
    answer(&slow, cx);
    assert_eq!(labels(cx), ["Ada", "9 Dec 2026", "10 Dec 2026", "8 Dec 2026"]);
    keys(cx, "enter");
    assert_eq!(drawn(&view, cx), "x 10 Dec 2026 ");
}

#[ui::test]
fn a_host_that_never_answers_still_offers_today(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "x\n");
    let _slow = slow(&view, cx);
    keys(cx, "document-end");
    type_text(cx, " @");
    keys(cx, "enter");
    assert_eq!(drawn(&view, cx), "x 9 Dec 2026 ");
    assert_eq!(markdown(&view, cx), "x @2026-12-09\n");
}
