// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Mentions and bookmarks through a fake host, in a headless window:
//! replaced searches are dropped, labels are saved and shown without a
//! host, and a bookmark's preview is asked for once and settled.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use common::{blocks, keys, markdown, open, settle, type_text};
use editor_blocks::bookmark;
use editor_gpui::host::{Host, HostFuture, Hosted, LinkPreview, MentionHit};
use editor_gpui::{EditorState, EditorView, MOST_HITS};
use editor_model::{BlockId, Position, PropValue, kinds};
use ui::{App, AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

/// An answer the test gives when it likes, and whether it was dropped.
struct Slot<T> {
    value: Option<T>,
    waker: Option<Waker>,
    dropped: bool,
}

struct Answer<T>(Rc<RefCell<Slot<T>>>);

impl<T: Unpin> Future for Answer<T> {
    type Output = T;

    fn poll(self: Pin<&mut Self>, task: &mut Context<'_>) -> Poll<T> {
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

impl<T> Drop for Answer<T> {
    fn drop(&mut self) {
        if let Ok(mut slot) = self.0.try_borrow_mut() {
            slot.dropped = true;
        }
    }
}

fn give<T>(slot: &Rc<RefCell<Slot<T>>>, value: T, cx: &mut VisualTestContext) {
    let waker = {
        let mut slot = slot.borrow_mut();
        slot.value = Some(value);
        slot.waker.take()
    };
    if let Some(waker) = waker {
        waker.wake();
    }
    settle(cx);
}

type Hits = Rc<RefCell<Slot<Vec<MentionHit>>>>;
type Search = (String, String, Hits);
type Preview = (String, Rc<RefCell<Slot<Option<LinkPreview>>>>);

#[derive(Default)]
struct Fake {
    searches: RefCell<Vec<Search>>,
    previews: RefCell<Vec<Preview>>,
    opened: RefCell<Vec<(String, String)>>,
}

#[derive(Clone)]
struct Shared(Rc<Fake>);

fn slot<T>() -> Rc<RefCell<Slot<T>>> {
    Rc::new(RefCell::new(Slot { value: None, waker: None, dropped: false }))
}

impl Host for Shared {
    fn search_mentions(&self, kind: &str, query: &str) -> HostFuture<Vec<MentionHit>> {
        let slot = slot();
        self.0.searches.borrow_mut().push((kind.to_owned(), query.to_owned(), slot.clone()));
        Box::pin(Answer(slot))
    }

    fn preview_link(&self, url: &str) -> HostFuture<Option<LinkPreview>> {
        let slot = slot();
        self.0.previews.borrow_mut().push((url.to_owned(), slot.clone()));
        Box::pin(Answer(slot))
    }

    fn open_mention(&self, kind: &str, id: &str, _: &mut App) -> bool {
        self.0.opened.borrow_mut().push((kind.to_owned(), id.to_owned()));
        true
    }
}

fn hosted(view: &Entity<EditorView>, host: Hosted, cx: &mut VisualTestContext) -> Rc<Fake> {
    let fake = Rc::new(Fake::default());
    let host = host_of(&fake, host);
    view.update(cx, |view, cx| view.set_host(Some(host), cx));
    fake
}

fn host_of(fake: &Rc<Fake>, like: Hosted) -> Hosted {
    Hosted::new(Shared(fake.clone())).with_mention_kinds(like.mention_kinds().to_vec())
}

fn plain() -> Hosted {
    Hosted::new(Shared(Rc::default()))
}

/// The searches asked for `query`, by kind.
fn asked(fake: &Fake, query: &str) -> Vec<(String, Hits)> {
    let searches = fake.searches.borrow();
    searches.iter().filter(|(_, q, _)| q == query).map(|(k, _, s)| (k.clone(), s.clone())).collect()
}

fn state<R>(
    view: &Entity<EditorView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&EditorState) -> R,
) -> R {
    view.read_with(cx, |view, cx| f(view.state().read(cx)))
}

#[ui::test]
fn replaced_searches_are_dropped_and_a_choice_is_saved(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "Ask\n");
    let fake = hosted(
        &view,
        plain().with_mention_kinds(vec![("acme.ticket".into(), "Tickets".into())]),
        cx,
    );
    keys(cx, "document-start end");
    type_text(cx, " @");
    let first = asked(&fake, "");
    let kinds: Vec<&str> = first.iter().map(|(kind, _)| kind.as_str()).collect();
    assert_eq!(kinds, ["user", "page", "date", "acme.ticket"]);
    assert!(state(&view, cx, |s| s.mention_menu().is_some() && !s.mention_shown()));

    // A newer query drops the searches before it.
    type_text(cx, "a");
    assert!(first.iter().all(|(_, slot)| slot.borrow().dropped), "the old futures are dropped");
    let old = state(&view, cx, |s| s.mention_menu().unwrap().asked());
    let late = vec![MentionHit::new("user", "u9", "Old")];
    let took = view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.set_mention_hits(old - 1, late, cx))
    });
    assert!(!took, "an answer to a replaced search is dropped");

    let now = asked(&fake, "a");
    assert_eq!(now.len(), 4);
    give(&now[0].1, vec![MentionHit::new("user", "u1", "Ada").detail("Design")], cx);
    give(&now[1].1, vec![], cx);
    give(&now[2].1, vec![], cx);
    give(&now[3].1, vec![MentionHit::new("acme.ticket", "t7", "Bug 7")], cx);
    let labels = state(&view, cx, |s| {
        s.mention_menu().unwrap().hits.iter().map(|hit| hit.label.clone()).collect::<Vec<_>>()
    });
    assert_eq!(labels, ["Ada", "Bug 7"]);

    keys(cx, "enter");
    assert!(state(&view, cx, |s| s.mention_menu().is_none()));
    assert_eq!(markdown(&view, cx), "Ask @Ada\n");
    // The mention is one step.
    keys(cx, "secondary-z");
    assert_eq!(markdown(&view, cx), "Ask @a\n");
}

#[ui::test]
fn the_menu_holds_its_limits_and_needs_a_host(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "x\n");
    keys(cx, "document-end");
    type_text(cx, " @");
    assert!(state(&view, cx, |s| s.mention_menu().is_none()), "no host, no menu");
    keys(cx, "backspace");

    let fake = hosted(&view, plain(), cx);
    type_text(cx, "@");
    let long = "é".repeat(200);
    let many: Vec<MentionHit> =
        (0..MOST_HITS + 5).map(|n| MentionHit::new("user", n.to_string(), long.clone())).collect();
    give(&asked(&fake, "")[0].1, many, cx);
    for (_, slot) in &asked(&fake, "")[1..] {
        give(slot, vec![], cx);
    }
    let (count, longest) = state(&view, cx, |s| {
        let hits = &s.mention_menu().unwrap().hits;
        (hits.len(), hits.iter().map(|hit| hit.label.len()).max().unwrap())
    });
    assert_eq!(count, MOST_HITS);
    assert!(longest <= editor_commands::MOST_LABEL_BYTES);
    keys(cx, "escape");
    assert!(state(&view, cx, |s| s.mention_menu().is_none()));

    // An address does not open it.
    type_text(cx, " a@");
    assert!(state(&view, cx, |s| s.mention_menu().is_none()));
}

/// A document holding a mention of Ada, made by choosing it.
fn mentioned(fake: &Fake, cx: &mut VisualTestContext) {
    keys(cx, "document-start end");
    type_text(cx, " @");
    for (kind, slot) in asked(fake, "") {
        let hits = if kind == "user" { vec![MentionHit::new("user", "u1", "Ada")] } else { vec![] };
        give(&slot, hits, cx);
    }
    keys(cx, "enter");
}

#[ui::test]
fn labels_survive_without_a_host_and_a_click_opens_a_mention(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, "Hi\n");
    let fake = hosted(&view, plain(), vcx);
    mentioned(&fake, vcx);
    assert_eq!(markdown(&view, vcx), "Hi @Ada\n");

    // A click on the mention opens it through the host.
    let first = blocks(&view, vcx)[0];
    let at = view.read_with(vcx, |view, _| view.caret_point(Position::new(first, 3))).unwrap();
    let on = at + point(px(6.), px(4.));
    assert_eq!(
        view.read_with(vcx, |view, cx| view.mention_at(on, cx)),
        Some(("user".into(), "u1".into()))
    );
    vcx.simulate_click(on, Modifiers::none());
    settle(vcx);
    assert_eq!(*fake.opened.borrow(), [("user".to_owned(), "u1".to_owned())]);

    // Saved and opened with no host, the label is still there.
    let bytes = view.read_with(vcx, |view, cx| view.state().read(cx).save()).unwrap();
    let html =
        view.read_with(vcx, |view, cx| editor_formats::to_html(&view.state().read(cx).snapshot()));
    assert!(html.contains("@Ada"));
    let (again, vcx) = open(cx, "");
    let state = vcx.update(|_, cx| cx.new(|_| EditorState::open(&bytes, 2).unwrap()));
    again.update(vcx, |view, cx| view.set_state(state, cx));
    settle(vcx);
    assert_eq!(markdown(&again, vcx), "Hi @Ada\n");
    let first = blocks(&again, vcx)[0];
    let after = again.read_with(vcx, |view, _| view.caret_point(Position::new(first, 6)));
    assert!(after.is_some(), "the caret has a place after the drawn label");
}

fn insert_bookmark(view: &Entity<EditorView>, url: &str, cx: &mut VisualTestContext) -> BlockId {
    let made = view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            let mut id = None;
            state.apply_edit(
                None,
                |edit| {
                    let new = edit.new_id();
                    id = Some(new);
                    let props = editor_model::Props::from([(
                        bookmark::URL.to_owned(),
                        PropValue::Text(url.to_owned()),
                    )]);
                    Some(editor_commands::Edit::new().insert_block(
                        None,
                        0,
                        new,
                        kinds::BOOKMARK,
                        props,
                        "",
                    ))
                },
                cx,
            );
            id
        })
    });
    settle(cx);
    made.unwrap()
}

#[ui::test]
fn a_bookmark_asks_for_its_preview_once_and_keeps_it(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, "notes\n");
    let fake = hosted(&view, plain(), vcx);
    let id = insert_bookmark(&view, "https://example.org/a", vcx);
    settle(vcx);
    assert_eq!(fake.previews.borrow().len(), 1, "asked once, however often it is drawn");
    let slot = fake.previews.borrow()[0].1.clone();
    let long = "t".repeat(bookmark::MOST_TITLE_BYTES + 10);
    give(&slot, Some(LinkPreview::new().title(long).site("Example").image("ref-1")), vcx);
    let prop = |view: &Entity<EditorView>, key: &str, cx: &mut VisualTestContext| {
        view.read_with(cx, |view, cx| {
            let doc = view.state().read(cx).snapshot();
            doc.get(id).and_then(|b| b.props.get(key).and_then(|v| v.as_text().map(str::to_owned)))
        })
    };
    assert_eq!(
        prop(&view, bookmark::TITLE, vcx).map(|t| t.len()),
        Some(bookmark::MOST_TITLE_BYTES)
    );
    assert_eq!(prop(&view, bookmark::SITE, vcx).as_deref(), Some("Example"));
    settle(vcx);
    assert_eq!(fake.previews.borrow().len(), 1);

    // Another editor reads the preview from the block and asks nothing.
    let bytes = view.read_with(vcx, |view, cx| view.state().read(cx).save()).unwrap();
    let (other, ocx) = open(cx, "");
    let other_fake = hosted(&other, plain(), ocx);
    let state = ocx.update(|_, cx| cx.new(|_| EditorState::open(&bytes, 3).unwrap()));
    other.update(ocx, |view, cx| view.set_state(state, cx));
    settle(ocx);
    assert!(other_fake.previews.borrow().is_empty());
    assert_eq!(prop(&other, bookmark::SITE, ocx).as_deref(), Some("Example"));
}

#[ui::test]
fn a_bookmark_removed_before_its_preview_drops_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "notes\n");
    let fake = hosted(&view, plain(), cx);
    let id = insert_bookmark(&view, "https://example.org/b", cx);
    let slot = fake.previews.borrow()[0].1.clone();
    keys(cx, "secondary-z");
    assert!(!blocks(&view, cx).contains(&id));
    assert!(slot.borrow().dropped);
    // With no host, a bookmark shows its address and asks nothing.
    view.update(cx, |view, cx| view.set_host(None, cx));
    keys(cx, "secondary-shift-z");
    assert!(blocks(&view, cx).contains(&id));
    assert_eq!(fake.previews.borrow().len(), 1);
}
