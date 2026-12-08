// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text the platform is composing is not final: input rules wait for
//! it, and so does the insert menu.
//!
//! Also here: the keys that move a block move every selected block.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, markdown, open, settle};
use editor_gpui::EditorView;
use editor_model::Selection;
use ui::{EntityInputHandler as _, TestAppContext};

#[ui::test]
fn input_rules_wait_for_the_end_of_a_composition(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "ab");
    keys(cx, "document-end enter");
    view.update_in(cx, |view: &mut EditorView, window, cx| {
        // What is being composed looks like a list prefix, and like a
        // heading prefix: neither turns the paragraph into anything.
        view.replace_and_mark_text_in_range(None, "- ", None, window, cx);
        assert!(view.marked_text_range(window, cx).is_some());
        view.replace_and_mark_text_in_range(None, "# ", None, window, cx);
        assert_eq!(view.marked_text_range(window, cx), Some(0..2));
        assert_eq!(view.text_for_range(0..2, &mut None, window, cx).as_deref(), Some("# "));
        view.replace_and_mark_text_in_range(None, "#\u{3042}", None, window, cx);
        assert_eq!(view.marked_text_range(window, cx), Some(0..2));
        // The text that is final in the end is plain text.
        view.replace_text_in_range(None, "\u{3042}", window, cx);
        assert_eq!(view.marked_text_range(window, cx), None);
    });
    settle(cx);
    assert_eq!(markdown(&view, cx), "ab\n\n\u{3042}\n");

    // A prefix that is final does fire its rule.
    keys(cx, "enter");
    view.update_in(cx, |view: &mut EditorView, window, cx| {
        view.replace_and_mark_text_in_range(None, "-", None, window, cx);
        view.replace_text_in_range(None, "- ", window, cx);
        view.replace_text_in_range(None, "item", window, cx);
    });
    settle(cx);
    assert_eq!(markdown(&view, cx), "ab\n\n\u{3042}\n\n- item\n");
}

#[ui::test]
fn a_composed_slash_opens_no_menu_until_it_is_final(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "ab");
    keys(cx, "document-end enter");
    let menu = |view: &ui::Entity<EditorView>, cx: &mut ui::VisualTestContext| {
        view.read_with(cx, |view, cx| view.state().read(cx).insert_menu().is_some())
    };
    view.update_in(cx, |view: &mut EditorView, window, cx| {
        view.replace_and_mark_text_in_range(None, "/", None, window, cx);
    });
    settle(cx);
    assert!(!menu(&view, cx));
    view.update_in(cx, |view: &mut EditorView, window, cx| {
        view.replace_text_in_range(None, "/", window, cx);
    });
    settle(cx);
    assert!(menu(&view, cx));
}

#[ui::test]
fn the_move_keys_move_every_selected_block(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "One\n\nTwo\n\nThree\n\nFour\n");
    let ids = blocks(&view, cx);
    let state = view.read_with(cx, |view, _| view.state().clone());
    state.update(cx, |state, cx| state.select(Selection::Blocks(vec![ids[1], ids[2]]), cx));
    keys(cx, "alt-shift-up");
    assert_eq!(markdown(&view, cx), "Two\n\nThree\n\nOne\n\nFour\n");
    // At the top the two stay as they are.
    keys(cx, "alt-shift-up");
    assert_eq!(markdown(&view, cx), "Two\n\nThree\n\nOne\n\nFour\n");
    keys(cx, "alt-shift-down alt-shift-down");
    assert_eq!(markdown(&view, cx), "One\n\nFour\n\nTwo\n\nThree\n");
    keys(cx, "secondary-z");
    assert_eq!(markdown(&view, cx), "One\n\nTwo\n\nThree\n\nFour\n");
}
