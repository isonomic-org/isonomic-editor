// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Escape and the arrows over block selections, and moving through the
//! format toolbar with the keys.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, markdown, open, selection};
use editor_gpui::{EditorView, FormatButton};
use editor_model::Selection;
use ui::{Entity, TestAppContext, VisualTestContext};

fn focus(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Option<FormatButton> {
    view.read_with(cx, |view, _| view.toolbar_focus())
}

#[ui::test]
fn escape_lifts_to_blocks_and_the_arrows_step_and_grow(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "one\n\ntwo\n\nthree\n");
    let ids = blocks(&view, cx);
    keys(cx, "down escape");
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![ids[1]]));
    keys(cx, "down");
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![ids[2]]));
    keys(cx, "up up");
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![ids[0]]));
    keys(cx, "up");
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![ids[0]]), "the top stays put");
    keys(cx, "shift-down shift-down");
    assert_eq!(selection(&view, cx), Selection::Blocks(ids.clone()));
    // Backspace takes all of it.
    keys(cx, "backspace");
    assert_eq!(markdown(&view, cx).trim(), "&nbsp;");

    // Escape with the search open ends the search first.
    keys(cx, "secondary-z");
    keys(cx, "secondary-f escape");
    assert!(view.read_with(cx, |view, cx| view.state().read(cx).found().is_none()));
}

#[ui::test]
fn shift_back_shrinks_a_block_selection(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "one\n\ntwo\n\nthree\n");
    let ids = blocks(&view, cx);
    keys(cx, "down escape shift-down");
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![ids[1], ids[2]]));
    keys(cx, "shift-up");
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![ids[1]]), "back to the anchor");
    keys(cx, "shift-up");
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![ids[0], ids[1]]), "and past it");
    keys(cx, "shift-down shift-down");
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![ids[1], ids[2]]));
}

#[ui::test]
fn the_toolbar_takes_the_keys_and_gives_them_back(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "alpha beta\n");
    let id = blocks(&view, cx)[0];
    keys(cx, "alt-f10");
    assert_eq!(focus(&view, cx), None, "no toolbar, nothing to move to");

    keys(cx, "shift-end alt-f10");
    assert_eq!(focus(&view, cx), Some(FormatButton::Mark(editor_model::MarkKind::Bold)));
    keys(cx, "left");
    assert_eq!(focus(&view, cx), Some(FormatButton::Link), "round to the last");
    keys(cx, "right right");
    assert_eq!(focus(&view, cx), Some(FormatButton::Mark(editor_model::MarkKind::Italic)));
    let before = selection(&view, cx);
    keys(cx, "enter");
    assert_eq!(markdown(&view, cx), "*alpha beta*\n", "Enter pressed Italic");
    assert_eq!(selection(&view, cx), before, "the arrows moved no caret");
    assert!(focus(&view, cx).is_some(), "the toolbar keeps the keys");

    // Color opens its row, and the keys go into it.
    for _ in 0..5 {
        keys(cx, "right");
    }
    assert_eq!(focus(&view, cx), Some(FormatButton::Color));
    keys(cx, "enter");
    assert!(view.read_with(cx, |view, _| view.color_palette_open()));
    assert_eq!(view.read_with(cx, |view, _| view.palette_focus()), Some(None));
    keys(cx, "right right enter");
    let color = view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        match &doc.get(id).unwrap().content {
            editor_model::Content::Inline(text) => text.marks_at(2).color.clone(),
            _ => None,
        }
    });
    assert_eq!(color.as_deref(), Some(editor_gpui::TEXT_COLORS[1]));
    assert!(!view.read_with(cx, |view, _| view.color_palette_open()));

    // Escape closes the row, then gives the keys back, then lifts.
    keys(cx, "enter");
    assert!(view.read_with(cx, |view, _| view.color_palette_open()));
    keys(cx, "escape");
    assert!(!view.read_with(cx, |view, _| view.color_palette_open()));
    assert_eq!(focus(&view, cx), Some(FormatButton::Color));
    keys(cx, "escape");
    assert_eq!(focus(&view, cx), None);
    assert_eq!(selection(&view, cx), before, "the text stays selected");
    keys(cx, "left");
    assert!(selection(&view, cx).is_caret(), "Left is the caret's again");
}
