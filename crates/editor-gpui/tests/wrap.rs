// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The caret at a soft wrap, where one offset is both the end of a line
//! and the start of the next: End leaves it on the upper line, and any
//! other way of reaching the offset puts it on the lower one.

extern crate ui as gpui;

mod common;

use common::{keys, markdown, open, selection, settle, type_text};
use editor_gpui::EditorView;
use ui::{Entity, Modifiers, Pixels, Point, TestAppContext, VisualTestContext, point, px};

fn head(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> (usize, Point<Pixels>) {
    let offset = selection(view, cx).head().unwrap().offset;
    (offset, view.read_with(cx, |view, cx| view.head_point(cx)).unwrap())
}

#[ui::test]
fn end_at_a_wrap_keeps_the_caret_on_its_line(cx: &mut TestAppContext) {
    let words = "wrap ".repeat(400);
    let (view, cx) = open(cx, words.trim_end());
    let (_, top) = head(&view, cx);
    keys(cx, "end");
    let (wrap, end) = head(&view, cx);
    assert_eq!(end.y, top.y, "drawn on the upper line");

    // Left and Right step from the wrap as from any other offset.
    keys(cx, "left");
    let (before, at) = head(&view, cx);
    assert_eq!(before + 1, wrap);
    assert_eq!(at.y, top.y);
    keys(cx, "right");
    let (back, lower) = head(&view, cx);
    assert_eq!(back, wrap);
    assert!(lower.y > top.y, "arriving by Right is the next line's start");

    // Down and up from the end of the upper line keep to line ends.
    keys(cx, "left end down");
    let (_, second) = head(&view, cx);
    assert!(second.y > top.y && second.y < lower.y + (lower.y - top.y), "{second:?}");
    keys(cx, "up");
    let (up, at) = head(&view, cx);
    assert!(up <= wrap && at.y == top.y, "down then up returns to the upper line: {up} {at:?}");

    // A click at the start of the lower line puts the caret there, even
    // though the offset is the same.
    keys(cx, "document-start end");
    assert_eq!(head(&view, cx), (wrap, end));
    cx.simulate_click(point(lower.x + px(1.), lower.y + px(4.)), Modifiers::none());
    settle(cx);
    let (clicked, at) = head(&view, cx);
    assert_eq!(clicked, wrap);
    assert_eq!(at.y, lower.y, "the click's line, not End's");

    // Typing at End's caret puts the text at the wrap.
    keys(cx, "document-start end");
    type_text(cx, "X");
    // Plain words, so the saved text has the same offsets.
    let text = markdown(&view, cx);
    assert_eq!(&text[wrap..wrap + 1], "X", "{text:?}");
}
