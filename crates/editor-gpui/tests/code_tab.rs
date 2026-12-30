// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tab and Shift-Tab inside a code block indent its lines; the block
//! stays where it is.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, markdown, open, selection};
use editor_gpui::EditorView;
use editor_model::Selection;
use ui::{Entity, TestAppContext, VisualTestContext};

fn select(view: &Entity<EditorView>, selection: Selection, cx: &mut VisualTestContext) {
    let state = view.read_with(cx, |view, _| view.state().clone());
    state.update(cx, |state, cx| state.select(selection, cx));
}

#[ui::test]
fn tab_indents_at_the_caret_and_shift_tab_takes_it_back(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "Above\n\n```\nfn main() {\nx();\n}\n```\n");
    let code = blocks(&view, cx)[1];
    // The caret before `x();`.
    select(&view, Selection::caret(code, 12), cx);
    keys(cx, "tab");
    assert_eq!(markdown(&view, cx), "Above\n\n```\nfn main() {\n  x();\n}\n```\n");
    assert_eq!(selection(&view, cx), Selection::caret(code, 14));
    assert_eq!(blocks(&view, cx), vec![blocks(&view, cx)[0], code], "the block did not move");
    keys(cx, "shift-tab");
    assert_eq!(markdown(&view, cx), "Above\n\n```\nfn main() {\nx();\n}\n```\n");
    assert_eq!(selection(&view, cx), Selection::caret(code, 12));
    // Nothing to take: nothing changes, and the block stays.
    keys(cx, "shift-tab");
    assert_eq!(markdown(&view, cx), "Above\n\n```\nfn main() {\nx();\n}\n```\n");
    // One undo step for the Tab.
    keys(cx, "tab");
    keys(cx, "secondary-z");
    assert_eq!(markdown(&view, cx), "Above\n\n```\nfn main() {\nx();\n}\n```\n");
}

#[ui::test]
fn tab_over_several_lines_indents_each(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "```\na\nb\nc\n```\n");
    let code = blocks(&view, cx)[0];
    // From inside `a` to the end of `b`.
    select(&view, Selection::range(code, 1, 3), cx);
    keys(cx, "tab");
    assert_eq!(markdown(&view, cx), "```\n  a\n  b\nc\n```\n");
    assert_eq!(selection(&view, cx), Selection::range(code, 3, 7));
    keys(cx, "shift-tab");
    assert_eq!(markdown(&view, cx), "```\na\nb\nc\n```\n");
    assert_eq!(selection(&view, cx), Selection::range(code, 1, 3));
}

#[ui::test]
fn tab_outside_code_still_indents_the_block(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "- one\n- two\n");
    let two = blocks(&view, cx)[1];
    select(&view, Selection::caret(two, 0), cx);
    keys(cx, "tab");
    assert_eq!(markdown(&view, cx), "- one\n  - two\n");
}

#[ui::test]
fn enter_keeps_the_current_code_lines_indent(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "```\na\n  λx\n```\n");
    let code = blocks(&view, cx)[0];
    select(&view, Selection::caret(code, 6), cx);
    keys(cx, "enter");
    assert_eq!(markdown(&view, cx), "```\na\n  λ\n  x\n```\n");
    assert_eq!(selection(&view, cx), Selection::caret(code, 9));
    keys(cx, "secondary-z");
    assert_eq!(markdown(&view, cx), "```\na\n  λx\n```\n");

    select(&view, Selection::caret(code, 3), cx);
    keys(cx, "enter");
    assert_eq!(selection(&view, cx), Selection::caret(code, 5));
    assert_eq!(markdown(&view, cx), "```\na\n \n  λx\n```\n");
}
