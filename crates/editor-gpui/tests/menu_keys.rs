// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The block menu opens from the keys, and a code block's languages and
//! a callout's icons are chosen with the arrows and Enter.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, markdown, open, selection, settle};
use editor_gpui::{BlockAction, CALLOUT_ICONS, EditorView, callout_icon};
use editor_model::{BlockId, Selection, kinds};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

fn select(view: &Entity<EditorView>, selection: Selection, cx: &mut VisualTestContext) {
    let state = view.read_with(cx, |view, _| view.state().clone());
    state.update(cx, |state, cx| state.select(selection, cx));
    settle(cx);
}

fn menu_block(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Option<BlockId> {
    view.read_with(cx, |view, cx| view.state().read(cx).block_menu().map(|menu| menu.block))
}

fn moved_to(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Option<BlockAction> {
    view.read_with(cx, |view, cx| view.state().read(cx).selected_block_action())
}

#[ui::test]
fn a_key_opens_the_block_menu_of_the_caret_s_block(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "one\n\ntwo\n");
    let two = blocks(&view, cx)[1];
    select(&view, Selection::caret(two, 1), cx);
    keys(cx, "secondary-/");
    assert_eq!(menu_block(&view, cx), Some(two));
    assert!(moved_to(&view, cx).is_some(), "the keys are on its first row");
    // The arrows and Enter work in it, and Escape closes it.
    keys(cx, "escape");
    assert_eq!(menu_block(&view, cx), None);
    keys(cx, "secondary-/");
    let rows = view.read_with(cx, |view, cx| view.state().read(cx).open_block_menu_rows());
    let delete = rows.iter().position(|(_, action)| *action == BlockAction::Delete).unwrap();
    for _ in 0..delete {
        keys(cx, "down");
    }
    assert_eq!(moved_to(&view, cx), Some(BlockAction::Delete));
    keys(cx, "enter");
    assert_eq!(markdown(&view, cx), "one\n");
}

#[ui::test]
fn the_languages_are_chosen_with_the_keys(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "```rust\nfn main() {}\n```\n");
    let code = blocks(&view, cx)[0];
    select(&view, Selection::caret(code, 3), cx);
    keys(cx, "secondary-/");
    assert_eq!(moved_to(&view, cx), Some(BlockAction::Language), "a code block's first row");
    keys(cx, "enter");
    let state = view.read_with(cx, |view, _| view.state().clone());
    assert_eq!(state.read_with(cx, |s, _| s.language_picker()), Some(code));
    let rust = editor_gpui::CODE_LANGUAGES.iter().position(|(_, name)| *name == "rust");
    assert_eq!(state.read_with(cx, |s, _| s.picker_focus()), rust, "the keys start on its own");
    keys(cx, "up");
    keys(cx, "enter");
    assert_eq!(markdown(&view, cx), "```python\nfn main() {}\n```\n");
    assert_eq!(state.read_with(cx, |s, _| s.language_picker()), None);
    assert_eq!(selection(&view, cx), Selection::caret(code, 0), "the caret is back in the code");
    keys(cx, "secondary-z");
    assert_eq!(markdown(&view, cx), "```rust\nfn main() {}\n```\n", "one undo step");
}

#[ui::test]
fn a_list_opened_with_the_pointer_takes_the_keys_too(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "```\nx\n```\n");
    let code = blocks(&view, cx)[0];
    let button = view.read_with(cx, |view, _| view.language_button_bounds(code));
    cx.simulate_click(button.expect("the button is drawn").center(), Modifiers::none());
    settle(cx);
    let state = view.read_with(cx, |view, _| view.state().clone());
    assert_eq!(state.read_with(cx, |s, _| s.picker_focus()), Some(0), "on plain text");
    // Round from the first to the last.
    keys(cx, "left");
    keys(cx, "enter");
    assert_eq!(markdown(&view, cx), "```yaml\nx\n```\n");
}

#[ui::test]
fn the_icon_picker_at_the_bottom_scrolls_into_view(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &"note\n\n".repeat(100));
    keys(cx, "document-end");
    view.update(cx, |view, cx| {
        view.state().update(cx, |s, cx| s.turn_into(kinds::CALLOUT, None, cx))
    });
    settle(cx);
    keys(cx, "secondary-/");
    keys(cx, "enter");
    let height = cx.update(|window, _| window.viewport_size().height);
    let choice = view.read_with(cx, |view, _| view.icon_choice_bounds(0)).unwrap();
    assert!(choice.bottom() <= height);
}

#[ui::test]
fn the_icons_are_chosen_with_the_keys(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "note\n");
    let id = blocks(&view, cx)[0];
    view.update(cx, |view, cx| {
        view.state().update(cx, |s, cx| s.turn_into(kinds::CALLOUT, None, cx))
    });
    settle(cx);
    select(&view, Selection::caret(id, 2), cx);
    keys(cx, "secondary-/");
    assert_eq!(moved_to(&view, cx), Some(BlockAction::Icon), "a callout's first row");
    keys(cx, "enter");
    keys(cx, "right");
    keys(cx, "right");
    keys(cx, "enter");
    let icon = view.read_with(cx, |view, cx| {
        callout_icon(view.state().read(cx).snapshot().get(id).unwrap()).to_owned()
    });
    assert_eq!(icon, CALLOUT_ICONS[2]);
    // Escape closes the list and changes nothing.
    keys(cx, "secondary-/");
    keys(cx, "enter");
    keys(cx, "right");
    keys(cx, "escape");
    let state = view.read_with(cx, |view, _| view.state().clone());
    assert_eq!(state.read_with(cx, |s, _| s.icon_picker()), None);
}

#[ui::test]
fn moving_the_caret_closes_a_list_and_gives_the_keys_back(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "```\nx\n```\n");
    let code = blocks(&view, cx)[0];
    let button = view.read_with(cx, |view, _| view.language_button_bounds(code));
    cx.simulate_click(button.expect("the button is drawn").center(), Modifiers::none());
    settle(cx);
    let state = view.read_with(cx, |view, _| view.state().clone());
    assert_eq!(state.read_with(cx, |s, _| s.language_picker()), Some(code));
    select(&view, Selection::caret(code, 1), cx);
    assert_eq!(state.read_with(cx, |s, _| s.language_picker()), None);
    keys(cx, "enter");
    assert_eq!(markdown(&view, cx), "```\nx\n\n```\n", "Enter is a line break again");
}

#[ui::test]
fn enter_returns_to_text_after_selecting_a_block(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "one\n\ntwo\n");
    let id = blocks(&view, cx)[0];
    for sequence in ["secondary-/ escape", "escape"] {
        keys(cx, sequence);
        assert_eq!(selection(&view, cx), Selection::Blocks(vec![id]));
        keys(cx, "enter");
        assert_eq!(selection(&view, cx), Selection::caret(id, 0));
    }
    common::type_text(cx, "abc");
    assert_eq!(markdown(&view, cx), "abcone\n\ntwo\n");
}
