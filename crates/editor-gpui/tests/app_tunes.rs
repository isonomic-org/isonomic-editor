// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An app's registered tunes in the block menu: a switch for a `Bool`
//! tune, a row per choice for another, checked when the block has it;
//! a type that takes only some tunes shows only those.

extern crate ui as gpui;

mod common;

use common::{blocks, settle};
use editor_blocks::{BlockSpec, Specs};
use editor_gpui::{BlockAction, EditorState, EditorView};
use editor_model::{
    BlockId, BlockSchema, ChildPolicy, ContentKind, PropType, PropValue, TuneDef, TunePolicy,
};
use ui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext, point, px};

const NOTE: &str = "acme.note";

struct Note;

impl BlockSpec for Note {
    fn name(&self) -> &'static str {
        NOTE
    }

    fn schema(&self) -> BlockSchema {
        let only = TunePolicy::Only(vec!["acme.pinned".into()]);
        BlockSchema::new(NOTE, ContentKind::Inline, ChildPolicy::Any).tunes(only)
    }
}

fn open(cx: &mut TestAppContext) -> (Entity<EditorView>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        editor_gpui::init(cx);
    });
    let pinned = TuneDef::new("acme.pinned", "Pinned", PropType::Bool, PropValue::Bool(false));
    let status =
        TuneDef::new("acme.status", "Status", PropType::Text, PropValue::Text("open".into()))
            .choice("open", "Open")
            .choice("done", "Done");
    let shown = TuneDef::new("acme.shown", "Shown", PropType::Bool, PropValue::Bool(true));
    let specs = Specs::with_tunes(vec![Box::new(Note)], vec![pinned, status, shown]).unwrap();
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| EditorState::from_markdown_with(specs, "text\n", 1, cx));
        let view = EditorView::new(state, cx);
        let focus = view.focus_handle(cx);
        window.focus(&focus, cx);
        view
    });
    settle(vcx);
    (view, vcx)
}

fn rows(
    view: &Entity<EditorView>,
    id: BlockId,
    cx: &mut VisualTestContext,
) -> Vec<(String, BlockAction)> {
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.open_block_menu(id, point(px(10.), px(10.)), cx);
            let rows = state.open_block_menu_rows();
            rows.into_iter().map(|(title, action)| (title.to_string(), action)).collect()
        })
    })
}

fn choose(view: &Entity<EditorView>, action: BlockAction, cx: &mut VisualTestContext) -> bool {
    let chosen = view
        .update(cx, |view, cx| view.state().update(cx, |s, cx| s.choose_block_action(action, cx)));
    settle(cx);
    chosen
}

fn tune(
    view: &Entity<EditorView>,
    id: BlockId,
    name: &str,
    cx: &mut VisualTestContext,
) -> Option<PropValue> {
    view.read_with(cx, |view, cx| {
        view.state().read(cx).snapshot().get(id)?.tunes.get(name).cloned()
    })
}

#[ui::test]
fn an_apps_tunes_are_rows_of_the_block_menu(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let paragraph = blocks(&view, cx)[0];
    let rows = rows(&view, paragraph, cx);
    let titles: Vec<&str> = rows.iter().map(|(title, _)| title.as_str()).collect();
    for title in ["Pinned", "Status: Open", "Status: Done", "No background", "Align center"] {
        assert!(titles.contains(&title), "{title} in {titles:?}");
    }
    let action = |title: &str| rows.iter().find(|(t, _)| t == title).unwrap().1;
    // A switch turns over; a choice is set, then cleared.
    assert!(choose(&view, action("Pinned"), cx));
    assert_eq!(tune(&view, paragraph, "acme.pinned", cx), Some(PropValue::Bool(true)));
    let _ = self::rows(&view, paragraph, cx);
    assert!(choose(&view, action("Pinned"), cx));
    assert_eq!(tune(&view, paragraph, "acme.pinned", cx), None);
    let _ = self::rows(&view, paragraph, cx);
    assert!(choose(&view, action("Status: Done"), cx));
    assert_eq!(tune(&view, paragraph, "acme.status", cx), Some(PropValue::Text("done".into())));
    let _ = self::rows(&view, paragraph, cx);
    assert!(choose(&view, action("Status: Done"), cx));
    assert_eq!(tune(&view, paragraph, "acme.status", cx), None);
    // A switch that is on by default turns off, and back on as nothing.
    let _ = self::rows(&view, paragraph, cx);
    assert!(choose(&view, action("Shown"), cx));
    assert_eq!(tune(&view, paragraph, "acme.shown", cx), Some(PropValue::Bool(false)));
    let _ = self::rows(&view, paragraph, cx);
    assert!(choose(&view, action("Shown"), cx));
    assert_eq!(tune(&view, paragraph, "acme.shown", cx), None);
}

#[ui::test]
fn a_type_that_takes_some_tunes_shows_only_those(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let paragraph = blocks(&view, cx)[0];
    // Turn the paragraph into a note, which takes only the pin.
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            let tx = editor_model::Transaction::new(editor_model::Intent::Command).op(
                editor_model::Op::SetKind {
                    id: paragraph,
                    kind: editor_model::BlockKind::new(NOTE),
                },
            );
            assert!(state.apply(tx, cx));
        })
    });
    settle(cx);
    let rows = rows(&view, paragraph, cx);
    let titles: Vec<&str> = rows.iter().map(|(title, _)| title.as_str()).collect();
    assert!(titles.contains(&"Pinned"));
    for absent in ["Status: Open", "No background", "Align center"] {
        assert!(!titles.contains(&absent), "{absent} in {titles:?}");
    }
}
