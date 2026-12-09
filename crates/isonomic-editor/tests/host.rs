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
    fn open_link(&self, url: &str) -> bool {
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
