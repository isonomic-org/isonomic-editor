// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Composed text that joins with the text next to it into one grapheme.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, markdown, open, selection, settle};
use editor_model::Selection;
use ui::{EntityInputHandler, TestAppContext};

#[ui::test]
fn composed_text_that_joins_the_next_grapheme_is_marked_from_its_start(cx: &mut TestAppContext) {
    // A man and a joiner before a woman make one grapheme; the caret goes
    // past all of it and the marked range still starts where the text does.
    let (view, cx) = open(cx, "\u{1f469}");
    let id = blocks(&view, cx)[0];
    view.update_in(cx, |view, window, cx| {
        view.replace_and_mark_text_in_range(None, "\u{1f468}\u{200d}", None, window, cx);
        assert_eq!(view.marked_text_range(window, cx), Some(0..3));
        view.replace_text_in_range(None, "\u{1f468}\u{200d}", window, cx);
        assert_eq!(view.marked_text_range(window, cx), None);
    });
    settle(cx);
    assert_eq!(selection(&view, cx), Selection::caret(id, 11));
    keys(cx, "enter");
    assert_eq!(blocks(&view, cx).len(), 2, "Enter splits after the joined grapheme");
}

#[ui::test]
fn composed_marks_that_join_the_letter_before_replace_only_themselves(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "e");
    let id = blocks(&view, cx)[0];
    keys(cx, "right");
    view.update_in(cx, |view, window, cx| {
        view.replace_and_mark_text_in_range(None, "\u{301}", None, window, cx);
        assert_eq!(view.marked_text_range(window, cx), Some(1..2));
        view.replace_and_mark_text_in_range(None, "\u{300}\u{301}", None, window, cx);
        assert_eq!(view.marked_text_range(window, cx), Some(1..3));
        view.replace_text_in_range(None, "\u{308}", window, cx);
    });
    settle(cx);
    assert_eq!(markdown(&view, cx), "e\u{308}\n");
    assert_eq!(selection(&view, cx), Selection::caret(id, 3));
}
