// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An editor made with an app's block specs offers their types in the
//! insert menu and among the types a block turns into.

extern crate ui as gpui;

mod common;

use common::{keys, settle};
use editor_blocks::{BlockSpec, MenuEntry, Specs};
use editor_gpui::{EditorState, EditorView, turn_into_entries_of};
use editor_model::*;
use ui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};

struct Note;

impl BlockSpec for Note {
    fn name(&self) -> &'static str {
        "acme.note"
    }

    fn schema(&self) -> BlockSchema {
        BlockSchema::new("acme.note", ContentKind::Inline, ChildPolicy::None)
    }

    fn menu(&self) -> Vec<MenuEntry> {
        vec![MenuEntry {
            title: "Sticky note",
            keywords: &["memo"],
            kind: "acme.note",
            props: Props::new(),
        }]
    }
}

fn open(cx: &mut TestAppContext) -> (Entity<EditorView>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        editor_gpui::init(cx);
    });
    let specs = Specs::with(vec![Box::new(Note)]).unwrap();
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| EditorState::from_markdown_with(specs, "one\n", 1, cx));
        let view = EditorView::new(state, cx);
        window.focus(&view.focus_handle(cx), cx);
        view
    });
    settle(vcx);
    (view, vcx)
}

#[ui::test]
fn the_insert_menu_offers_and_inserts_an_app_type(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let first = view.read_with(cx, |view, cx| view.state().read(cx).snapshot().root()[0]);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.select(Selection::caret(first, 3), cx))
    });
    keys(cx, "enter / s t i c k");
    settle(cx);
    let titles = view.read_with(cx, |view, cx| {
        let menu = view.state().read(cx).insert_menu().cloned();
        menu.map(|menu| menu.entries.iter().map(|entry| entry.title).collect::<Vec<_>>())
    });
    assert_eq!(titles, Some(vec!["Sticky note"]));
    keys(cx, "enter");
    settle(cx);
    let kinds: Vec<String> = view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        doc.flat().iter().map(|id| doc.get(*id).unwrap().kind.to_string()).collect()
    });
    assert_eq!(kinds, ["paragraph", "acme.note"]);
}

#[test]
fn a_block_can_turn_into_an_app_type() {
    let specs = Specs::with(vec![Box::new(Note)]).unwrap();
    let entries = turn_into_entries_of(&specs, &specs.registry());
    assert!(entries.iter().any(|entry| entry.kind == "acme.note"));
    let standard = Specs::standard();
    assert!(
        !turn_into_entries_of(&standard, &standard.registry())
            .iter()
            .any(|e| e.kind == "acme.note")
    );
}

#[ui::test]
fn an_opened_or_previewed_document_keeps_the_apps_types(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let first = view.read_with(cx, |view, cx| view.state().read(cx).snapshot().root()[0]);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.select(Selection::caret(first, 3), cx))
    });
    keys(cx, "enter / s t i c k enter");
    settle(cx);
    let (bytes, top) = view.read_with(cx, |view, cx| {
        let state = view.state().read(cx);
        (state.save().unwrap(), state.save_top(10))
    });
    let specs = Specs::with(vec![Box::new(Note)]).unwrap();
    let kinds = |state: &EditorState| -> Vec<String> {
        let doc = state.snapshot();
        doc.flat().iter().map(|id| doc.get(*id).unwrap().kind.to_string()).collect()
    };
    let opened = EditorState::open_with(specs.clone(), &bytes, 2).unwrap();
    assert_eq!(kinds(&opened), ["paragraph", "acme.note"]);
    assert!(opened.snapshot().registry().is_known(&BlockKind::new("acme.note")));
    let preview = EditorState::preview_with(specs, &top, 3).unwrap();
    assert_eq!(kinds(&preview), ["paragraph", "acme.note"]);
    assert!(preview.snapshot().registry().is_known(&BlockKind::new("acme.note")));
}
