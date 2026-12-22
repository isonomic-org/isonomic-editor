// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Templates in the insert menu, from a fake host in a headless window
//! (B51).

extern crate ui as gpui;

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use common::{blocks, keys, markdown, open, settle, type_text};
use editor_gpui::host::{Host, HostFuture, Hosted, TemplateHit};
use editor_gpui::{EditorView, Preset, TEMPLATE_GROUP};
use editor_model::BlockId;
use ui::{App, Entity, TestAppContext, VisualTestContext};

/// A host with templates it answers with at once, or never.
#[derive(Default)]
struct Shelf {
    hits: RefCell<Vec<TemplateHit>>,
    fragment: RefCell<Option<Vec<u8>>>,
    silent: Cell<bool>,
    listed: Cell<u32>,
    fetched: RefCell<Vec<String>>,
}

struct Fake(Rc<Shelf>);

impl Host for Fake {
    fn templates(&self, _: &mut App) -> HostFuture<Vec<TemplateHit>> {
        self.0.listed.set(self.0.listed.get() + 1);
        if self.0.silent.get() {
            return Box::pin(std::future::pending());
        }
        let hits = self.0.hits.borrow().clone();
        Box::pin(async move { hits })
    }

    fn template(&self, id: &str, _: &mut App) -> HostFuture<Option<Vec<u8>>> {
        self.0.fetched.borrow_mut().push(id.to_owned());
        let fragment = self.0.fragment.borrow().clone();
        Box::pin(async move { fragment })
    }
}

fn hosted(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Rc<Shelf> {
    let shelf = Rc::<Shelf>::default();
    let titles = [("t1", "Meeting notes"), ("t2", "Weekly meeting"), ("", "No ID")];
    shelf.hits.replace(titles.map(|(id, title)| TemplateHit::new(id, title)).to_vec());
    shelf.fragment.replace(Some(fragment(cx)));
    let host = Hosted::new(Fake(shelf.clone()));
    view.update(cx, |view, cx| view.set_host(Some(host), cx));
    settle(cx);
    shelf
}

/// The blocks of `# Agenda` and `- one`, as an app saves them.
fn fragment(cx: &mut VisualTestContext) -> Vec<u8> {
    use ui::AppContext as _;
    let state = cx.new(|cx| editor_gpui::EditorState::from_markdown("# Agenda\n\n- one\n", 9, cx));
    state.read_with(cx, |state, _| state.fragment(&state.snapshot().flat())).unwrap()
}

fn titles(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Option<Vec<String>> {
    view.read_with(cx, |view, cx| {
        let state = view.state().read(cx);
        let menu = state.insert_menu()?;
        Some(menu.templates.iter().map(|hit| hit.title.clone()).collect())
    })
}

#[ui::test]
fn the_menu_lists_the_hosts_templates_and_puts_one_in(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "");
    let shelf = hosted(&view, cx);
    type_text(cx, "/");
    assert_eq!(titles(&view, cx).unwrap(), ["Meeting notes", "Weekly meeting"]);
    let last = view.read_with(cx, |view, cx| {
        view.state().read(cx).insert_menu().unwrap().groups().last().copied()
    });
    assert_eq!(last, Some(TEMPLATE_GROUP));
    type_text(cx, "meeting");
    assert_eq!(titles(&view, cx).unwrap(), ["Meeting notes", "Weekly meeting"]);
    assert_eq!(shelf.listed.get(), 1, "asked once for each opening");
    keys(cx, "down enter");
    assert_eq!(*shelf.fetched.borrow(), ["t2"]);
    assert_eq!(markdown(&view, cx), "# Agenda\n\n- one\n");

    // Again, after it: no block is in the document twice.
    keys(cx, "document-end enter enter");
    type_text(cx, "/weekly");
    keys(cx, "enter");
    assert_eq!(markdown(&view, cx), "# Agenda\n\n- one\n\n# Agenda\n\n- one\n");
    let ids = blocks(&view, cx);
    let unique: std::collections::HashSet<BlockId> = ids.iter().copied().collect();
    assert_eq!(unique.len(), ids.len());
}

#[ui::test]
fn a_menu_closes_once_neither_types_nor_templates_match(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "");
    let shelf = hosted(&view, cx);
    type_text(cx, "/zzz");
    assert_eq!(titles(&view, cx), None);
    keys(cx, "enter");
    assert_eq!(blocks(&view, cx).len(), 2, "Enter is the text's again");

    // While the host has not answered, the types are offered alone.
    shelf.silent.set(true);
    type_text(cx, "/head");
    assert_eq!(titles(&view, cx).unwrap(), Vec::<String>::new());
    type_text(cx, "zz");
    assert_eq!(titles(&view, cx), None);
    keys(cx, "enter");
    assert_eq!(blocks(&view, cx).len(), 3);
}

#[ui::test]
fn what_the_host_does_not_give_changes_nothing(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "");
    type_text(cx, "/meeting");
    assert_eq!(titles(&view, cx), None, "no templates without a host");
    keys(cx, "secondary-a backspace");

    let shelf = hosted(&view, cx);
    for bad in [None, Some(b"not a fragment".to_vec()), Some(vec![0xff])] {
        shelf.fragment.replace(bad);
        type_text(cx, "/meeting");
        keys(cx, "enter");
        assert_eq!(markdown(&view, cx).trim(), "", "only what was typed is gone");
    }
    assert_eq!(shelf.fetched.borrow().len(), 3);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.set_preset(Preset::ReadOnly, cx);
            assert!(!state.insert_fragment(b"{}", cx));
        })
    });
}
