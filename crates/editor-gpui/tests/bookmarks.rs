// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bookmark blocks through a fake host, in a headless window: the
//! address typed in the row, the preview asked once for that address
//! and settled with no undo step of its own.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use common::{blocks, keys, open, settle, type_text};
use editor_blocks::bookmark;
use editor_commands::Edit;
use editor_gpui::host::{Host, HostFuture, Hosted, LinkPreview};
use editor_gpui::{EditorState, EditorView, Preset};
use editor_model::{BlockId, PropValue, Props, kinds};
use ui::{AppContext as _, Entity, TestAppContext, VisualTestContext};

#[derive(Default)]
struct Slot {
    value: Option<Option<LinkPreview>>,
    waker: Option<Waker>,
    dropped: bool,
}

type Shared = Rc<RefCell<Slot>>;

struct Answer(Shared);

impl Future for Answer {
    type Output = Option<LinkPreview>;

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

/// A host that writes down the addresses it is asked about.
#[derive(Clone, Default)]
struct Fake(Rc<RefCell<Vec<(String, Shared)>>>);

impl Host for Fake {
    fn preview_link(&self, url: &str) -> HostFuture<Option<LinkPreview>> {
        let slot = Shared::default();
        self.0.borrow_mut().push((url.to_owned(), slot.clone()));
        Box::pin(Answer(slot))
    }
}

fn hosted(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Fake {
    let fake = Fake::default();
    view.update(cx, |view, cx| view.set_host(Some(Hosted::new(fake.clone())), cx));
    settle(cx);
    fake
}

fn give(slot: &Shared, preview: LinkPreview, cx: &mut VisualTestContext) {
    let waker = {
        let mut slot = slot.borrow_mut();
        slot.value = Some(Some(preview));
        slot.waker.take()
    };
    if let Some(waker) = waker {
        waker.wake();
    }
    settle(cx);
}

fn edit(
    view: &Entity<EditorView>,
    cx: &mut VisualTestContext,
    make: impl FnOnce(&mut editor_commands::CommandCx<'_>) -> Option<Edit>,
) {
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.apply_edit(None, make, cx))
    });
    settle(cx);
}

/// Inserts a bookmark at the top holding `url`, as one step.
fn insert(view: &Entity<EditorView>, url: &str, cx: &mut VisualTestContext) -> BlockId {
    let mut made = None;
    edit(view, cx, |edit| {
        let id = edit.new_id();
        made = Some(id);
        let props = Props::from([(bookmark::URL.to_owned(), PropValue::Text(url.to_owned()))]);
        Some(Edit::new().insert_block(None, 0, id, kinds::BOOKMARK, props, ""))
    });
    made.unwrap()
}

fn text(
    view: &Entity<EditorView>,
    id: BlockId,
    key: &str,
    cx: &mut VisualTestContext,
) -> Option<String> {
    view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        doc.get(id).and_then(|b| b.props.get(key).and_then(|v| v.as_text().map(str::to_owned)))
    })
}

#[ui::test]
fn a_preview_is_asked_once_cut_to_its_limits_and_read_by_other_editors(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, "notes\n");
    let fake = hosted(&view, vcx);
    let id = insert(&view, "https://example.org/a", vcx);
    settle(vcx);
    assert_eq!(fake.0.borrow().len(), 1, "asked once, however often it is drawn");
    let slot = fake.0.borrow()[0].1.clone();
    let long = "t".repeat(bookmark::MOST_TITLE_BYTES + 10);
    give(&slot, LinkPreview::new().title(long).site("Example").image("ref-1"), vcx);
    let title = text(&view, id, bookmark::TITLE, vcx).unwrap();
    assert_eq!(title.len(), bookmark::MOST_TITLE_BYTES);
    assert_eq!(text(&view, id, bookmark::SITE, vcx).as_deref(), Some("Example"));
    assert_eq!(text(&view, id, bookmark::PREVIEWED, vcx).as_deref(), Some("https://example.org/a"));
    settle(vcx);
    assert_eq!(fake.0.borrow().len(), 1);

    // Another editor reads the preview from the block and asks nothing.
    let bytes = view.read_with(vcx, |view, cx| view.state().read(cx).save()).unwrap();
    // The preview is no undo step: one undo takes the bookmark away.
    keys(vcx, "secondary-z");
    assert!(!blocks(&view, vcx).contains(&id));
    let (other, ocx) = open(cx, "");
    let other_fake = hosted(&other, ocx);
    let state = ocx.update(|_, cx| cx.new(|_| EditorState::open(&bytes, 3).unwrap()));
    other.update(ocx, |view, cx| view.set_state(state, cx));
    settle(ocx);
    assert!(other_fake.0.borrow().is_empty());
}

#[ui::test]
fn an_address_undone_before_its_preview_takes_none(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "notes\n");
    let fake = hosted(&view, cx);
    let id = insert(&view, "", cx);
    assert!(fake.0.borrow().is_empty(), "no address, nothing asked");
    let set = |url: &'static str| {
        move |_: &mut editor_commands::CommandCx<'_>| {
            Some(Edit::new().set_prop(id, bookmark::URL, url))
        }
    };
    edit(&view, cx, set("https://example.org/a"));
    let first = fake.0.borrow()[0].1.clone();
    keys(cx, "secondary-z");
    assert_eq!(text(&view, id, bookmark::URL, cx).as_deref(), Some(""));
    assert!(first.borrow().dropped, "the question is dropped with its address");

    edit(&view, cx, set("https://example.org/b"));
    let asked: Vec<String> = fake.0.borrow().iter().map(|(url, _)| url.clone()).collect();
    assert_eq!(asked, ["https://example.org/a", "https://example.org/b"]);
    let second = fake.0.borrow()[1].1.clone();
    give(&second, LinkPreview::new().title("B").image("ref-b"), cx);
    assert_eq!(text(&view, id, bookmark::TITLE, cx).as_deref(), Some("B"));
    assert_eq!(text(&view, id, bookmark::PREVIEWED, cx).as_deref(), Some("https://example.org/b"));

    // A new address whose preview has only a site leaves nothing of B's.
    edit(&view, cx, set("https://example.org/c"));
    let third = fake.0.borrow()[2].1.clone();
    give(&third, LinkPreview::new().site("C site"), cx);
    assert_eq!(text(&view, id, bookmark::TITLE, cx).as_deref(), Some(""));
    assert_eq!(text(&view, id, bookmark::IMAGE, cx).as_deref(), Some(""));
    assert_eq!(text(&view, id, bookmark::SITE, cx).as_deref(), Some("C site"));
}

#[ui::test]
fn another_host_drops_the_first_ones_question_and_is_asked_itself(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "notes\n");
    let first = hosted(&view, cx);
    insert(&view, "https://example.org/e", cx);
    let slot = first.0.borrow()[0].1.clone();
    let second = hosted(&view, cx);
    assert!(slot.borrow().dropped, "the first host's question is dropped");
    assert_eq!(second.0.borrow().len(), 1, "the new host is asked");
}

#[ui::test]
fn the_address_field_sets_a_web_address_as_one_step(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "notes\n");
    let fake = hosted(&view, cx);
    keys(cx, "document-end enter");
    type_text(cx, "/bookm");
    keys(cx, "enter");
    let id = view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        doc.flat().into_iter().find(|id| doc.get(*id).unwrap().kind.is(kinds::BOOKMARK))
    });
    let id = id.expect("the menu made a bookmark");
    assert!(view.read_with(cx, |view, _| view.has_address_field(id)));

    // The field has the keyboard. A non-address sets nothing.
    type_text(cx, "not a link");
    keys(cx, "enter");
    assert_eq!(text(&view, id, bookmark::URL, cx), None);
    keys(cx, "secondary-a");
    type_text(cx, "example.org");
    keys(cx, "enter");
    assert_eq!(text(&view, id, bookmark::URL, cx).as_deref(), Some("https://example.org"));
    assert_eq!(fake.0.borrow().len(), 1);
    assert!(!view.read_with(cx, |view, _| view.has_address_field(id)), "the field is let go");
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.undo(cx)));
    settle(cx);
    assert_eq!(text(&view, id, bookmark::URL, cx), None, "one step");
}

#[ui::test]
fn without_a_host_or_read_only_a_bookmark_asks_nothing(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "notes\n");
    let empty = insert(&view, "", cx);
    let full = insert(&view, "https://example.org/c", cx);
    assert!(!view.read_with(cx, |view, _| view.has_address_field(empty)));

    let fake = hosted(&view, cx);
    assert!(view.read_with(cx, |view, _| view.has_address_field(empty)));
    assert_eq!(fake.0.borrow().len(), 1);
    let slot = fake.0.borrow()[0].1.clone();
    keys(cx, "secondary-z");
    assert!(!blocks(&view, cx).contains(&full));
    assert!(slot.borrow().dropped, "removed before its preview, the question is dropped");

    let (other, ocx) = open(cx, "notes\n");
    let ids = {
        let empty = insert(&other, "", ocx);
        (empty, insert(&other, "https://example.org/d", ocx))
    };
    other.update(ocx, |view, cx| {
        view.state().update(cx, |s, cx| s.set_preset(Preset::ReadOnly, cx))
    });
    let other_fake = hosted(&other, ocx);
    assert!(other_fake.0.borrow().is_empty(), "read-only asks nothing");
    assert!(!other.read_with(ocx, |view, _| view.has_address_field(ids.0)));
}
