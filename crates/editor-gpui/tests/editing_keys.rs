// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The editing keys and typed input rules, in a headless window: what
//! typing at the start of a block makes, marks by key, indent and
//! outdent, block types by key, select-all in steps, and leaving
//! containers with Enter and Backspace.

extern crate ui as gpui;

mod common;

use common::{keys, markdown, open, selection, type_text};
use ui::TestAppContext;

#[ui::test]
fn typed_prefixes_turn_a_paragraph_into_its_block(cx: &mut TestAppContext) {
    for (typed, expected) in [
        ("# a", "# a\n"),
        ("## a", "## a\n"),
        ("### a", "### a\n"),
        ("- a", "- a\n"),
        ("* a", "- a\n"),
        ("1. a", "1. a\n"),
        ("[] a", "- [ ] a\n"),
        ("[x] a", "- [x] a\n"),
        ("> a", "> a\n"),
    ] {
        let (view, cx) = open(cx, "");
        type_text(cx, typed);
        assert_eq!(markdown(&view, cx), expected, "typed {typed:?}");
    }
}

#[ui::test]
fn typed_fences_and_dividers_make_their_blocks(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "");
    type_text(cx, "```");
    assert!(markdown(&view, cx).starts_with("```"), "{:?}", markdown(&view, cx));
    let (view, cx) = open(cx, "");
    type_text(cx, "---");
    assert!(markdown(&view, cx).trim_start().starts_with("---"), "{:?}", markdown(&view, cx));
}

#[ui::test]
fn a_prefix_in_the_middle_of_text_stays_text(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "");
    type_text(cx, "a # b");
    assert_eq!(markdown(&view, cx), "a # b\n");
}

#[ui::test]
fn mark_keys_toggle_marks_on_a_selection(cx: &mut TestAppContext) {
    for (key, expected) in [
        ("secondary-b", "**word**"),
        ("secondary-i", "*word*"),
        ("secondary-shift-x", "~~word~~"),
        ("secondary-e", "`word`"),
    ] {
        let (view, cx) = open(cx, "word");
        keys(cx, "secondary-a");
        keys(cx, key);
        assert_eq!(markdown(&view, cx), format!("{expected}\n"), "{key}");
        keys(cx, key);
        assert_eq!(markdown(&view, cx), "word\n", "{key} again removes it");
    }
}

#[ui::test]
fn a_mark_chosen_at_a_caret_applies_to_what_is_typed_next(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "ab");
    keys(cx, "right");
    keys(cx, "secondary-b");
    type_text(cx, "X");
    keys(cx, "secondary-b");
    type_text(cx, "Y");
    assert_eq!(markdown(&view, cx), "a**X**Yb\n");
}

#[ui::test]
fn typing_at_the_end_of_bold_text_stays_bold(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "**ab** c");
    keys(cx, "document-start right right");
    type_text(cx, "X");
    assert_eq!(markdown(&view, cx), "**abX** c\n");
}

#[ui::test]
fn tab_nests_a_list_item_and_shift_tab_lifts_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "- one\n- two\n");
    keys(cx, "down tab");
    assert_eq!(markdown(&view, cx), "- one\n  - two\n");
    keys(cx, "shift-tab");
    assert_eq!(markdown(&view, cx), "- one\n- two\n");
    keys(cx, "tab secondary-z");
    assert_eq!(markdown(&view, cx), "- one\n- two\n");
}

#[ui::test]
fn the_first_item_cannot_be_nested(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "- one\n- two\n");
    keys(cx, "document-start tab");
    assert_eq!(markdown(&view, cx), "- one\n- two\n");
}

#[ui::test]
fn block_type_keys_turn_the_block_and_back(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "word");
    for (key, expected) in [
        ("secondary-alt-1", "# word\n"),
        ("secondary-alt-2", "## word\n"),
        ("secondary-alt-3", "### word\n"),
        ("secondary-alt-4", "- [ ] word\n"),
        ("secondary-alt-5", "- word\n"),
        ("secondary-alt-6", "1. word\n"),
        ("secondary-alt-0", "word\n"),
    ] {
        keys(cx, key);
        assert_eq!(markdown(&view, cx), expected, "{key}");
    }
}

#[ui::test]
fn select_all_widens_step_by_step(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "one two\n\nthree\n");
    keys(cx, "secondary-a");
    let text = selection(&view, cx);
    assert!(text.head().is_some());
    keys(cx, "secondary-a");
    let block = selection(&view, cx);
    assert_ne!(block, text, "the second press selects more");
    keys(cx, "secondary-a secondary-a");
    keys(cx, "backspace");
    assert!(markdown(&view, cx).trim().is_empty() || markdown(&view, cx).trim() == "&nbsp;");
}

#[ui::test]
fn enter_in_an_empty_item_leaves_the_list_and_backspace_unwraps(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "- one\n");
    keys(cx, "document-end enter");
    assert_eq!(markdown(&view, cx), "- one\n-\n");
    keys(cx, "enter");
    assert_eq!(markdown(&view, cx), "- one\n\n&nbsp;\n");
    let (view, cx) = open(cx, "> said\n");
    keys(cx, "document-start backspace");
    assert_eq!(markdown(&view, cx), "said\n");
    let (view, cx) = open(cx, "one\n\ntwo\n");
    keys(cx, "document-start down backspace");
    assert_eq!(markdown(&view, cx), "onetwo\n");
}
