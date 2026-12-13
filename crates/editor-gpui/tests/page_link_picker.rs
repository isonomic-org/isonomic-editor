// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The page-link picker: `[[` opens the mention menu held to pages. It
//! asks the host for pages only, offers no dates, and a choice puts a
//! page mention in place of the `[[` and the query, as one undo step.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{blocks, keys, markdown, open, settle, type_text};
use editor_gpui::EditorView;
use editor_gpui::host::{Host, HostFuture, Hosted, MentionHit};
use ui::{App, Entity, TestAppContext, VisualTestContext};

#[derive(Default)]
struct Fake {
    searched: RefCell<Vec<(String, String)>>,
}

struct Shared(Rc<Fake>);

impl Host for Shared {
    fn search_mentions(&self, kind: &str, query: &str) -> HostFuture<Vec<MentionHit>> {
        self.0.searched.borrow_mut().push((kind.to_owned(), query.to_owned()));
        let hits = match kind {
            "user" => vec![MentionHit::new("user", "u1", "Ada")],
            "page" => vec![
                MentionHit::new("page", "p1", "Roadmap"),
                MentionHit::new("page", "p2", "Retro notes"),
            ],
            _ => vec![],
        };
        Box::pin(std::future::ready(hits))
    }

    fn open_mention(&self, _: &str, _: &str, _: &mut App) -> bool {
        true
    }
}

fn hosted(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Rc<Fake> {
    let fake = Rc::new(Fake::default());
    view.update(cx, |view, cx| view.set_host(Some(Hosted::new(Shared(fake.clone()))), cx));
    settle(cx);
    fake
}

/// The open menu: whether it is the page picker, and its hits.
fn menu(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Option<(bool, Vec<String>)> {
    view.read_with(cx, |view, cx| {
        let menu = view.state().read(cx).mention_menu()?;
        Some((menu.is_page_links(), menu.hits.iter().map(|hit| hit.label.clone()).collect()))
    })
}

fn drawn(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> String {
    let first = blocks(view, cx)[0];
    view.read_with(cx, |view, cx| view.drawn_text(first, cx)).unwrap()
}

#[ui::test]
fn two_brackets_offer_pages_only_and_a_choice_is_one_step(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "See\n");
    let fake = hosted(&view, cx);
    keys(cx, "document-end");
    type_text(cx, " [");
    assert_eq!(menu(&view, cx), None, "one bracket opens nothing");
    type_text(cx, "[");
    settle(cx);
    let (pages, hits) = menu(&view, cx).expect("the picker opens");
    assert!(pages);
    assert_eq!(hits, ["Roadmap", "Retro notes"], "pages only: no people, no dates");
    assert!(fake.searched.borrow().iter().all(|(kind, _)| kind == "page"), "asks for pages only");

    type_text(cx, "ret");
    settle(cx);
    assert_eq!(fake.searched.borrow().last().cloned(), Some(("page".into(), "ret".into())));
    keys(cx, "down enter");
    assert_eq!(menu(&view, cx), None);
    assert_eq!(drawn(&view, cx), "See @Retro notes ");
    assert_eq!(markdown(&view, cx), "See @Retro notes\n");

    keys(cx, "secondary-z");
    assert_eq!(drawn(&view, cx), "See [[ret", "one undo step takes the link back");
}

#[ui::test]
fn closing_brackets_end_the_query_and_escape_keeps_the_text(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "\n");
    let fake = hosted(&view, cx);
    type_text(cx, "[[Road]]");
    settle(cx);
    assert_eq!(fake.searched.borrow().last().cloned(), Some(("page".into(), "Road".into())));
    keys(cx, "enter");
    assert_eq!(drawn(&view, cx), "@Roadmap ");

    keys(cx, "enter");
    type_text(cx, "[[");
    assert!(menu(&view, cx).is_some());
    keys(cx, "escape");
    assert_eq!(menu(&view, cx), None);
    assert_eq!(markdown(&view, cx).matches('[').count(), 2, "the brackets stay as typed");
}

#[ui::test]
fn brackets_after_a_letter_or_without_a_host_offer_nothing(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "\n");
    type_text(cx, "[[");
    settle(cx);
    // Open, with nothing to offer and so not drawn: no dates of its own.
    assert_eq!(menu(&view, cx), Some((true, Vec::new())));
    let shown = view.read_with(cx, |view, cx| view.state().read(cx).mention_shown());
    assert!(!shown, "without a host there are no pages to offer");

    let (view, cx) = open(cx, "\n");
    hosted(&view, cx);
    type_text(cx, "a[[");
    assert_eq!(menu(&view, cx), None, "brackets against a letter are text");
}
