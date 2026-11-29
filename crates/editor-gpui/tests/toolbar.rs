// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The format toolbar over selected text.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, markdown, open, settle};
use editor_gpui::{EditorView, FormatButton};
use editor_model::{MarkKind, Position};
use ui::{Bounds, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext, point, px};

fn toolbar(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    view.read_with(cx, |view, _| view.format_toolbar_bounds())
}

fn press(view: &Entity<EditorView>, button: FormatButton, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        view.update(cx, |view, cx| view.press_format_button(button, window, cx));
    });
    settle(cx);
}

#[ui::test]
fn the_toolbar_floats_over_selected_text_only(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "intro\n\nmore\n\nalpha beta\n");
    let ids = blocks(&view, cx);
    assert_eq!(toolbar(&view, cx), None, "a caret has no toolbar");

    keys(cx, "down down shift-right shift-right shift-right");
    let bar = toolbar(&view, cx).expect("selected text has one");
    let text = view.read_with(cx, |view, _| view.caret_point(Position::new(ids[2], 0))).unwrap();
    assert!(bar.bottom() <= text.y, "above the selection: {bar:?} {text:?}");

    // The first button bolds, and a second press takes it away.
    let bold = bar.origin + point(px(10.), bar.size.height / 2.);
    cx.simulate_click(bold, Modifiers::none());
    settle(cx);
    assert_eq!(markdown(&view, cx), "intro\n\nmore\n\n**alp**ha beta\n");
    assert!(toolbar(&view, cx).is_some(), "the selection, and the toolbar, stay");
    cx.simulate_click(bold, Modifiers::none());
    settle(cx);
    assert_eq!(markdown(&view, cx), "intro\n\nmore\n\nalpha beta\n");

    keys(cx, "right");
    assert_eq!(toolbar(&view, cx), None, "gone with the selection");
}

#[ui::test]
fn the_toolbar_marks_and_links(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "alpha beta\n");
    keys(cx, "shift-end");
    press(&view, FormatButton::Mark(MarkKind::Italic), cx);
    press(&view, FormatButton::Mark(MarkKind::Code), cx);
    assert_eq!(markdown(&view, cx), "*`alpha beta`*\n");
    press(&view, FormatButton::Link, cx);
    assert_eq!(toolbar(&view, cx), None, "the link bar takes its place");
}
