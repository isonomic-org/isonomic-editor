// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An app's host through `ExtensionsBuilder::host`, behind the
//! `extend-preview` feature.
#![cfg(feature = "extend-preview")]

extern crate ui as gpui;

use std::cell::RefCell;
use std::rc::Rc;

use editor_gpui::EditorView;
use isonomic_editor::extend::Extensions;
use isonomic_editor::host::Host;
use isonomic_editor::{Editor, Options};
use ui::{App, TestAppContext};

struct AppHost {
    opened: Rc<RefCell<Vec<String>>>,
}

impl Host for AppHost {
    fn open_link(&self, url: &str, _: &mut ui::App) -> bool {
        self.opened.borrow_mut().push(url.to_owned());
        true
    }
}

fn open_link(editor: &Editor, url: &str, cx: &mut App) -> bool {
    let view = editor.element(cx).downcast::<EditorView>().expect("the editor's view");
    view.update(cx, |view, cx| view.open_link(url, cx))
}

#[ui::test]
fn the_sets_host_opens_links_and_a_load_keeps_it(cx: &mut TestAppContext) {
    cx.update(isonomic_editor::init);
    let opened = Rc::new(RefCell::new(Vec::new()));
    let extensions = Extensions::new().host(AppHost { opened: opened.clone() }).build().unwrap();
    let options = Options::new(1).extensions(extensions);
    let editor = cx.update(|cx| Editor::from_markdown("hi\n", options, cx));
    assert!(cx.update(|cx| open_link(&editor, "example.org", cx)));
    assert!(!cx.update(|cx| open_link(&editor, "javascript:alert(1)", cx)));
    let bytes = cx.read(|cx| editor.save(cx)).unwrap();
    cx.update(|cx| editor.load(&bytes, 2, cx)).unwrap();
    assert!(cx.update(|cx| open_link(&editor, "https://example.org/b", cx)));
    assert_eq!(*opened.borrow(), ["https://example.org", "https://example.org/b"]);
    assert_eq!(cx.opened_url(), None, "the platform opens nothing");
}

#[ui::test]
fn without_a_host_links_open_as_before(cx: &mut TestAppContext) {
    cx.update(isonomic_editor::init);
    // A set with no host is the same as no set, for links.
    let extensions = Extensions::new().build().unwrap();
    for (at, options) in
        [Options::new(1), Options::new(2).extensions(extensions)].into_iter().enumerate()
    {
        let editor = cx.update(|cx| Editor::from_markdown("hi\n", options, cx));
        let url = format!("https://example.org/{at}");
        assert!(cx.update(|cx| open_link(&editor, &url, cx)));
        assert_eq!(cx.opened_url(), Some(url));
    }
}

struct Seen;

impl isonomic_editor::extend::BlockSpec for Seen {
    fn name(&self) -> &'static str {
        "acme.seen"
    }

    fn schema(&self) -> isonomic_editor::extend::BlockSchema {
        use isonomic_editor::extend::{BlockSchema, ChildPolicy, ContentKind};
        BlockSchema::new("acme.seen", ContentKind::None, ChildPolicy::None)
    }
}

/// A view that writes down whether its block's context has a host.
struct SeenView {
    saw: Rc<RefCell<Vec<bool>>>,
}

impl isonomic_editor::extend::BlockView for SeenView {
    fn render(
        &self,
        block: &isonomic_editor::extend::BlockCx<'_>,
        _: &mut ui::Window,
        _: &mut ui::App,
    ) -> ui::AnyElement {
        self.saw.borrow_mut().push(block.host().is_some());
        ui::IntoElement::into_any_element(ui::div())
    }
}

struct Panics;

impl Host for Panics {
    fn open_link(&self, _: &str, _: &mut ui::App) -> bool {
        panic!("the host fails on purpose");
    }
}

struct Window {
    editor: Editor,
}

impl ui::Render for Window {
    fn render(&mut self, _: &mut ui::Window, cx: &mut ui::Context<Self>) -> impl ui::IntoElement {
        self.editor.element(cx)
    }
}

const SEEN_DOC: &str = concat!(
    "first\n\n",
    "```isonomic:acme.seen\n",
    r#"{"children":[],"content":null,"id":"0000000000000000000000000000000a","props":{},"tunes":{},"type":"acme.seen"}"#,
    "\n```\n",
);

#[ui::test]
fn a_block_view_reaches_the_host_and_host_faults_are_reported(cx: &mut TestAppContext) {
    use isonomic_editor::extend::FaultKind;
    cx.update(isonomic_editor::init);
    let saw = Rc::new(RefCell::new(Vec::new()));
    let extensions = Extensions::new()
        .block_with_view(Seen, SeenView { saw: saw.clone() })
        .host(Panics)
        .build()
        .unwrap();
    let editor =
        cx.update(|cx| Editor::from_markdown(SEEN_DOC, Options::new(1).extensions(extensions), cx));
    let heard: Rc<RefCell<Vec<isonomic_editor::Change>>> = Rc::default();
    let log = heard.clone();
    let _sub = cx.update(|cx| {
        editor.subscribe(cx, move |_, change, _| log.borrow_mut().push(change.clone()))
    });
    let (_window, vcx) = cx.add_window_view(|_, _| Window { editor: editor.clone() });
    vcx.run_until_parked();
    vcx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(saw.borrow().last(), Some(&true), "the view's context has the host");

    // A host that panics denies, and the editor reports it once, with
    // no block type.
    assert!(!vcx.update(|_, cx| open_link(&editor, "https://example.org", cx)));
    assert!(!vcx.update(|_, cx| open_link(&editor, "https://example.org", cx)));
    vcx.run_until_parked();
    let faults = vcx.read(|cx| editor.faults(cx));
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!(
        (faults[0].kind.as_str(), faults[0].fault, faults[0].count),
        ("", FaultKind::Host, 2)
    );
    let reported =
        heard.borrow().iter().filter(|c| matches!(c, isonomic_editor::Change::Faulted(_))).count();
    assert_eq!(reported, 1, "sent once per kind of fault");
}

#[test]
fn mention_kinds_are_named_as_block_types_are() {
    use isonomic_editor::extend::ExtendError;
    let host = || AppHost { opened: Rc::default() };
    let good = Extensions::new().host(host()).mention_kind("acme.ticket", "Tickets").build();
    assert!(good.is_ok());
    for bad in ["ticket", "Acme.Ticket", "isonomic.page"] {
        let built = Extensions::new().host(host()).mention_kind(bad, "Bad").build();
        assert!(matches!(built, Err(ExtendError::MentionKind(name)) if name == bad), "{bad}");
    }
    let twice = Extensions::new().mention_kind("acme.ticket", "A").mention_kind("acme.ticket", "B");
    assert!(matches!(twice.build(), Err(ExtendError::MentionKind(_))));
}
