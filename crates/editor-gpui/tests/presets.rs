// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Presets: a full page, a compact composer and a read-only document.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, markdown, open, selection, settle, type_text};
use editor_gpui::{EditorView, Preset, SubmitPolicy};
use editor_model::{BlockId, Position, Selection};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

fn set(view: &Entity<EditorView>, preset: Preset, cx: &mut VisualTestContext) {
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.set_preset(preset, cx)));
    settle(cx);
}

/// Presses where a row's handle would be, left of its text.
fn press_handle(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) -> bool {
    let text = view.read_with(cx, |view, _| view.caret_point(Position::new(id, 0))).unwrap();
    cx.simulate_click(text + point(px(-12.), px(8.)), Modifiers::none());
    settle(cx);
    view.read_with(cx, |view, cx| view.state().read(cx).block_menu().is_some())
}

fn menu_titles(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<&'static str> {
    view.read_with(cx, |view, cx| {
        let state = view.state().read(cx);
        state.insert_menu().map(|menu| menu.entries.iter().map(|e| e.title).collect())
    })
    .unwrap_or_default()
}

#[ui::test]
fn a_compact_editor_offers_fewer_blocks_and_submits(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "hello\n");
    let state = view.read_with(cx, |view, _| view.state().clone());
    assert_eq!(state.read_with(cx, |state, _| state.preset()), Preset::Document);
    keys(cx, "end enter");
    type_text(cx, "/");
    let all = menu_titles(&view, cx);
    keys(cx, "escape backspace backspace");

    set(&view, Preset::Compact, cx);
    assert_eq!(state.read_with(cx, |state, _| state.submit_policy()), SubmitPolicy::Submit);
    keys(cx, "shift-enter");
    type_text(cx, "/");
    let offered = menu_titles(&view, cx);
    assert!(offered.len() < all.len(), "{offered:?} of {all:?}");
    assert!(!offered.iter().any(|title| title.starts_with("Heading")), "{offered:?}");
    assert!(offered.contains(&"Quote"), "{offered:?}");
    keys(cx, "escape backspace");

    // Neither the input rule nor the key makes a heading; a list is fine.
    type_text(cx, "# a");
    assert_eq!(markdown(&view, cx), "hello\n\n# a\n", "kept as text");
    let word = if cfg!(target_os = "macos") { "cmd-alt" } else { "ctrl-alt" };
    keys(cx, &format!("{word}-1"));
    assert_eq!(markdown(&view, cx), "hello\n\n# a\n", "no heading from the key");
    keys(cx, "home");
    keys(cx, "shift-end backspace");
    type_text(cx, "- item");
    assert_eq!(markdown(&view, cx), "hello\n\n- item\n");

    // No handle and no block menu.
    let first = blocks(&view, cx)[0];
    assert!(!press_handle(&view, first, cx), "no block menu");

    // Back to a document, and the handle opens it again.
    set(&view, Preset::Document, cx);
    assert_eq!(state.read_with(cx, |state, _| state.submit_policy()), SubmitPolicy::Newline);
    assert!(press_handle(&view, first, cx));
}

#[ui::test]
fn a_read_only_editor_selects_and_changes_nothing(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "hello world\n");
    let id = blocks(&view, cx)[0];
    keys(cx, "document-start shift-end");
    settle(cx);
    assert!(view.read_with(cx, |view, _| view.format_toolbar_bounds()).is_some());
    keys(cx, "document-end");
    set(&view, Preset::ReadOnly, cx);
    assert!(view.read_with(cx, |view, cx| view.state().read(cx).is_read_only()));

    type_text(cx, "x");
    keys(cx, "enter backspace");
    assert_eq!(markdown(&view, cx), "hello world\n");

    // The selection moves, and no toolbar floats over it.
    keys(cx, "document-start shift-end");
    settle(cx);
    let end = Position::new(id, "hello world".len());
    assert_eq!(selection(&view, cx), Selection::Text { anchor: Position::new(id, 0), head: end });
    assert!(view.read_with(cx, |view, _| view.format_toolbar_bounds()).is_none());
    assert!(!press_handle(&view, id, cx), "no block menu");

    set(&view, Preset::Document, cx);
    keys(cx, "document-end");
    type_text(cx, "!");
    assert_eq!(markdown(&view, cx), "hello world!\n");
}
