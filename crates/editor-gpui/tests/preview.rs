// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The top of a saved document, shown at once while the whole of it
//! is read, then swapped for it.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, markdown, open, selection, settle, type_text};
use editor_gpui::EditorState;
use editor_model::Selection;
use ui::{AppContext as _, TestAppContext};

fn document() -> String {
    (1..=40).map(|n| format!("Paragraph {n}.\n\n")).collect()
}

#[ui::test]
fn a_preview_shows_the_top_and_the_whole_document_takes_over(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &document());
    let ids = blocks(&view, cx);
    let whole = markdown(&view, cx);
    let (saved, top) = view.read_with(cx, |view, cx| {
        let state = view.state().read(cx);
        (state.save().unwrap(), state.save_top(10))
    });

    // The preview holds the first ten blocks, with their IDs.
    let preview = EditorState::preview(&top, 9).unwrap();
    assert!(preview.is_read_only());
    let preview = cx.update(|_, cx| cx.new(|_| preview));
    view.update(cx, |view, cx| view.set_state(preview, cx));
    settle(cx);
    assert_eq!(blocks(&view, cx), ids[..10]);
    assert!(whole.starts_with(&markdown(&view, cx)));
    assert!(view.read_with(cx, |view, _| view.drawn_leaves()) > 0, "it is drawn");

    // The caret moves, and nothing changes it.
    keys(cx, "document-start down down");
    assert_eq!(selection(&view, cx), Selection::caret(ids[2], 0));
    let shown = markdown(&view, cx);
    type_text(cx, "x");
    keys(cx, "enter backspace secondary-z");
    assert_eq!(markdown(&view, cx), shown, "a preview refuses edits and undo");
    assert_eq!(selection(&view, cx), Selection::caret(ids[2], 0));

    // The whole document takes over with the caret where it was.
    let full = EditorState::open(&saved, 3).unwrap();
    assert!(!full.is_read_only());
    let full = cx.update(|_, cx| cx.new(|_| full));
    view.update(cx, |view, cx| view.set_state(full, cx));
    settle(cx);
    assert_eq!(blocks(&view, cx), ids);
    assert_eq!(selection(&view, cx), Selection::caret(ids[2], 0));
    type_text(cx, "x");
    assert!(markdown(&view, cx).contains("xParagraph 3."), "it edits");
}

#[ui::test]
fn a_top_that_is_not_a_document_is_refused(_cx: &mut TestAppContext) {
    for top in ["", "not json", "{\"format\":\"other\",\"blocks\":[]}", "{\"blocks\":[]}"] {
        assert!(EditorState::preview(top, 9).is_err(), "{top:?}");
    }
}
