// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A Compact editor is as tall as its text: it grows as lines are
//! added and shrinks as they go. A Document editor fills its window.

extern crate ui as gpui;

mod common;

use common::{keys, open, settle};
use editor_gpui::{EditorView, Preset};
use ui::{Entity, Pixels, VisualTestContext};

fn height(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Pixels {
    view.read_with(cx, |view, _| view.rows_bounds().size.height)
}

fn compact(view: &Entity<EditorView>, cx: &mut VisualTestContext) {
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.set_preset(Preset::Compact, cx))
    });
    settle(cx);
    settle(cx);
}

#[ui::test]
fn a_compact_editor_grows_and_shrinks_with_its_text(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, "one\n");
    compact(&view, cx);
    let one = height(&view, cx);
    let window = cx.update(|window, _| window.viewport_size().height);
    assert!(one > Pixels::ZERO && one < window / 2., "one line: {one:?} of {window:?}");
    keys(cx, "end shift-enter t w o shift-enter t h r e e");
    settle(cx);
    settle(cx);
    let three = height(&view, cx);
    assert!(three > one * 2., "three lines are taller: {one:?} then {three:?}");
    // Deleting the two blocks added takes it back to one line.
    for _ in 0..="two\nthree".len() {
        keys(cx, "backspace");
    }
    settle(cx);
    settle(cx);
    assert_eq!(common::markdown(&view, cx), "one\n");
    let back = height(&view, cx);
    assert_eq!(back, one, "it shrinks back: {three:?} then {back:?}");
}

#[ui::test]
fn a_document_editor_fills_its_window(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, "one\n");
    let window = cx.update(|window, _| window.viewport_size().height);
    assert_eq!(height(&view, cx), window);
}
