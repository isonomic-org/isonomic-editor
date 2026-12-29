// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Deleting to the start or the end of the line as it is drawn.

extern crate ui as gpui;

mod common;

use common::{keys, markdown, open, selection, settle};
use editor_gpui::EditorView;
use ui::{Entity, TestAppContext, VisualTestContext};

/// The keys that delete to the line's start and end on this platform.
const LINE_START: &str =
    if cfg!(target_os = "macos") { "cmd-backspace" } else { "ctrl-shift-backspace" };
const LINE_END: &str = if cfg!(target_os = "macos") { "cmd-delete" } else { "ctrl-shift-delete" };

fn undo(view: &Entity<EditorView>, cx: &mut VisualTestContext) {
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.undo(cx)));
    settle(cx);
}

#[ui::test]
fn the_keys_delete_to_either_end_of_the_line(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "first\n\nalpha beta gamma\n");
    keys(cx, "down word-right word-right");
    assert_eq!(selection(&view, cx).head().unwrap().offset, 10);

    keys(cx, LINE_START);
    assert_eq!(markdown(&view, cx), "first\n\n gamma\n");
    undo(&view, cx);
    assert_eq!(markdown(&view, cx), "first\n\nalpha beta gamma\n", "one undo step");

    // Undo selects what came back; Right leaves the caret after it.
    keys(cx, "right");
    keys(cx, LINE_END);
    assert_eq!(markdown(&view, cx), "first\n\nalpha beta\n");

    // At the start of a block, it joins the block above, as Backspace does.
    keys(cx, "home");
    keys(cx, LINE_START);
    assert_eq!(markdown(&view, cx), "firstalpha beta\n");
}

#[ui::test]
fn a_selection_is_deleted_as_it_is(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "alpha beta gamma\n");
    keys(cx, "word-right shift-right shift-right");
    keys(cx, LINE_END);
    assert_eq!(markdown(&view, cx), "alphaeta gamma\n");
}

#[ui::test]
fn a_wrapped_line_loses_only_its_own_text(cx: &mut TestAppContext) {
    let words = "wrap ".repeat(400);
    let (view, cx) = open(cx, words.trim_end());
    keys(cx, "end");
    let wrap = selection(&view, cx).head().unwrap().offset;
    assert!(wrap < words.trim_end().len(), "the paragraph wraps");
    keys(cx, "right right");
    keys(cx, LINE_START);
    let left = view.read_with(cx, |view, cx| view.state().read(cx).markdown());
    assert_eq!(left.len(), words.trim_end().len() + 1 - 2, "only the two characters of this line");
    assert!(left.starts_with(&words[..wrap]), "the line above is untouched");
}

#[cfg(target_os = "macos")]
#[ui::test]
fn command_arrows_move_and_select_to_line_edges(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "first\n\nalpha beta\n\nlast\n");
    let id = common::blocks(&view, cx)[1];
    keys(cx, "down right cmd-left");
    assert_eq!(selection(&view, cx), editor_model::Selection::caret(id, 0));
    keys(cx, "cmd-right");
    assert_eq!(selection(&view, cx), editor_model::Selection::caret(id, 10));
    keys(cx, "left cmd-shift-left");
    assert_eq!(selection(&view, cx), editor_model::Selection::range(id, 9, 0));
    keys(cx, "cmd-shift-right");
    assert_eq!(selection(&view, cx), editor_model::Selection::range(id, 9, 10));
}
