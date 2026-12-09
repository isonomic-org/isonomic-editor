// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Links through an app's host, and an editor with none, in a
//! headless window.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::future::Future;
use std::pin::pin;
use std::rc::Rc;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};

use common::{blocks, markdown, open, selection, settle, type_text};
use editor_gpui::EditorView;
use editor_gpui::host::{Host, HostError, Hosted, ImageLoad, Incoming, Pick, Progress, Source};
use editor_model::{Position, Selection};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

/// A host that writes down the links it is given and answers `opens`.
struct FakeHost {
    opened: Rc<RefCell<Vec<String>>>,
    opens: bool,
}

impl Host for FakeHost {
    fn open_link(&self, url: &str, _: &mut ui::App) -> bool {
        self.opened.borrow_mut().push(url.to_owned());
        self.opens
    }
}

/// A host that panics on every link.
struct PanickingHost;

impl Host for PanickingHost {
    fn open_link(&self, _: &str, _: &mut ui::App) -> bool {
        panic!("the host fails");
    }
}

/// A host that offers nothing.
struct Silent;

impl Host for Silent {}

fn give_host(view: &Entity<EditorView>, host: Option<Hosted>, cx: &mut VisualTestContext) {
    view.update(cx, |view, cx| view.set_host(host, cx));
}

fn fake(
    view: &Entity<EditorView>,
    opens: bool,
    cx: &mut VisualTestContext,
) -> Rc<RefCell<Vec<String>>> {
    let opened = Rc::new(RefCell::new(Vec::new()));
    give_host(view, Some(Hosted::new(FakeHost { opened: opened.clone(), opens })), cx);
    opened
}

fn open_link(view: &Entity<EditorView>, url: &str, cx: &mut VisualTestContext) -> bool {
    let opened = view.update(cx, |view, cx| view.open_link(url, cx));
    settle(cx);
    opened
}

/// A click with the command modifier on the first character of the
/// first block, which the document starts with a link on.
fn click_link(view: &Entity<EditorView>, cx: &mut VisualTestContext) {
    let first = blocks(view, cx)[0];
    let at = view.read_with(cx, |view, _| view.caret_point(Position::new(first, 1))).unwrap();
    let secondary = cx.update(|_, cx| Modifiers::secondary_key(cx));
    cx.simulate_click(at + point(px(0.), px(4.)), secondary);
    settle(cx);
}

fn ready<T>(future: impl Future<Output = T>) -> T {
    let mut future = pin!(future);
    match future.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("a default answer is ready at once"),
    }
}

#[ui::test]
fn without_a_host_web_and_mail_links_open_through_the_platform(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, "[go](https://example.org/a) there\n");
    click_link(&view, vcx);
    assert_eq!(vcx.opened_url().as_deref(), Some("https://example.org/a"));
    assert_eq!(markdown(&view, vcx), "[go](https://example.org/a) there\n");

    assert!(open_link(&view, "example.org/manual", vcx));
    assert_eq!(vcx.opened_url().as_deref(), Some("https://example.org/manual"));
    assert!(open_link(&view, "mailto:someone@example.org", vcx));
    assert_eq!(vcx.opened_url().as_deref(), Some("mailto:someone@example.org"));
    for refused in ["javascript:alert(1)", "file:///etc/passwd", "notes", ""] {
        assert!(!open_link(&view, refused, vcx), "{refused:?}");
    }
    assert_eq!(vcx.opened_url().as_deref(), Some("mailto:someone@example.org"));
}

#[ui::test]
fn with_a_host_every_link_goes_to_it(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, "[go](https://example.org/a) there\n");
    let opened = fake(&view, true, vcx);
    click_link(&view, vcx);
    assert_eq!(*opened.borrow(), ["https://example.org/a"]);
    assert_eq!(vcx.opened_url(), None, "the platform opens nothing");

    // The list of schemes still holds, and a bare domain is a web address.
    assert!(open_link(&view, "example.org/manual", vcx));
    assert!(!open_link(&view, "javascript:alert(1)", vcx));
    assert!(!open_link(&view, "file:///etc/passwd", vcx));
    assert_eq!(*opened.borrow(), ["https://example.org/a", "https://example.org/manual"]);

    // A host that does not open a link leaves it unopened.
    let declined = fake(&view, false, vcx);
    assert!(!open_link(&view, "https://example.org/b", vcx));
    assert_eq!(*declined.borrow(), ["https://example.org/b"]);
    assert_eq!(vcx.opened_url(), None);

    // Taking the host away goes back to the platform.
    give_host(&view, None, vcx);
    assert!(open_link(&view, "https://example.org/c", vcx));
    assert_eq!(vcx.opened_url().as_deref(), Some("https://example.org/c"));
}

#[ui::test]
fn links_to_blocks_are_followed_by_the_editor(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, "alpha\n\nbeta\n");
    let opened = fake(&view, true, vcx);
    let ids = blocks(&view, vcx);
    let here = editor_gpui::block_link(ids[1]);
    assert!(open_link(&view, &format!("https://example.org/doc{here}"), vcx));
    assert_eq!(selection(&view, vcx), Selection::caret(ids[1], 0));
    assert!(opened.borrow().is_empty(), "a block here never reaches the host");

    // One that is not here goes to the host, when its address may open.
    let gone = editor_gpui::block_link(editor_model::BlockId(7));
    let elsewhere = format!("https://example.org/doc{gone}");
    assert!(open_link(&view, &elsewhere, vcx));
    assert!(!open_link(&view, &gone, vcx));
    assert_eq!(*opened.borrow(), [elsewhere]);
}

#[ui::test]
fn a_host_that_panics_denies_and_the_editor_goes_on(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, "[go](https://example.org/a) there\n");
    give_host(&view, Some(Hosted::new(PanickingHost)), vcx);
    click_link(&view, vcx);
    assert!(!open_link(&view, "https://example.org/a", vcx));
    assert_eq!(vcx.opened_url(), None);
    // The editor still takes typing.
    type_text(vcx, "!");
    assert!(markdown(&view, vcx).contains('!'));
}

#[ui::test]
fn a_host_that_offers_nothing_denies_everything(cx: &mut TestAppContext) {
    let host = Silent;
    cx.update(|cx| {
        assert!(!host.open_link("https://example.org", cx));
        assert!(!host.open_mention("user", "u1", cx));
        assert!(matches!(host.image("ref"), ImageLoad::Denied));
        let file = Incoming::new("a.txt", "text/plain", Source::Bytes(Arc::from(&b"a"[..])));
        assert_eq!(ready(host.store(file, Progress::default(), cx)), Err(HostError::Denied));
        assert!(ready(host.pick(Pick::Image, cx)).is_empty());
        assert!(!Hosted::new(Silent).open_link("https://example.org", cx));
    });
    assert_eq!(ready(host.preview_link("https://example.org")), None);
    assert!(ready(host.search_mentions("user", "a")).is_empty());
    assert_eq!(ready(host.mention("user", "u1")), None);

    let progress = Progress::default();
    progress.set(2.0);
    assert_eq!(progress.get(), 1.0);
    progress.set(f32::NAN);
    assert_eq!(progress.get(), 0.0);
}
