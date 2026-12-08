// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Composed text that joins with the text next to it into one grapheme.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, markdown, open, selection, settle, type_text};
use editor_gpui::EditorView;
use editor_model::{
    ATOM_CHAR, Atom, Content, InlineText, Intent, Marks, Op, Props, Selection, Transaction,
};
use ui::{Entity, EntityInputHandler, TestAppContext, VisualTestContext};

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

/// The head block's rich text.
fn inline(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> InlineText {
    view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        match &doc.get(doc.flat()[0]).unwrap().content {
            Content::Inline(inline) => inline.clone(),
            _ => panic!("no rich text"),
        }
    })
}

/// Each character of the head block, and whether it is bold.
fn bold(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<(char, bool)> {
    let inline = inline(view, cx);
    let mut out = Vec::new();
    let mut at = 0;
    for run in inline.runs() {
        out.extend(inline.text()[at..at + run.len].chars().map(|c| (c, run.marks.bold)));
        at += run.len;
    }
    out
}

#[ui::test]
fn a_composition_that_joins_the_letter_before_keeps_its_first_text(cx: &mut TestAppContext) {
    // The composed mark joins the "e" into one grapheme, so its range
    // starts inside one: no further update is applied until it ends,
    // and the text is neither doubled nor split.
    let (view, cx) = open(cx, "e");
    let id = blocks(&view, cx)[0];
    keys(cx, "right");
    view.update_in(cx, |view, window, cx| {
        view.replace_and_mark_text_in_range(None, "\u{301}", None, window, cx);
        assert_eq!(view.marked_text_range(window, cx), Some(1..2));
        view.replace_and_mark_text_in_range(None, "\u{300}\u{301}", None, window, cx);
        assert_eq!(view.marked_text_range(window, cx), Some(1..2));
        view.replace_text_in_range(None, "\u{308}", window, cx);
    });
    settle(cx);
    assert_eq!(markdown(&view, cx), "e\u{301}\n");
    assert_eq!(selection(&view, cx), Selection::caret(id, 3));
    type_text(cx, "x");
    assert_eq!(markdown(&view, cx), "e\u{301}x\n");
}

#[ui::test]
fn a_composition_next_to_bold_text_keeps_the_bold(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "**e**a");
    keys(cx, "right");
    view.update_in(cx, |view, window, cx| {
        view.replace_and_mark_text_in_range(None, "\u{301}", None, window, cx);
        view.replace_text_in_range(None, "\u{301}", window, cx);
    });
    settle(cx);
    let marks = bold(&view, cx);
    assert_eq!(marks[0], ('e', true));
    assert_eq!(marks.last(), Some(&('a', false)));
    // Composed text that joins a bold grapheme after it leaves that
    // grapheme bold.
    let (view, cx) = open(cx, "a**\u{1f469}**");
    keys(cx, "right");
    view.update_in(cx, |view, window, cx| {
        view.replace_and_mark_text_in_range(None, "\u{1f468}\u{200d}", None, window, cx);
        view.replace_text_in_range(None, "\u{1f468}", window, cx);
    });
    settle(cx);
    let marks = bold(&view, cx);
    assert_eq!(marks[0], ('a', false));
    assert_eq!(marks.last(), Some(&('\u{1f469}', true)));
}

#[ui::test]
fn a_composition_after_an_atom_keeps_the_atom(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "a");
    let id = blocks(&view, cx)[0];
    view.update_in(cx, |view, _, cx| {
        view.state().update(cx, |s, cx| {
            let atom = Atom { kind: "mention".into(), attrs: Props::default() };
            let with = InlineText::atom(atom, Marks::default());
            let op = Op::ReplaceText { id, range: 1..1, with };
            s.store_mut().apply(&Transaction::new(Intent::Command).op(op), None).unwrap();
            s.refresh(cx);
            s.select(Selection::caret(id, 1 + ATOM_CHAR.len_utf8()), cx);
        });
    });
    settle(cx);
    view.update_in(cx, |view, window, cx| {
        view.replace_and_mark_text_in_range(None, "\u{301}", None, window, cx);
        view.replace_and_mark_text_in_range(None, "\u{300}", None, window, cx);
        view.replace_text_in_range(None, "\u{301}", window, cx);
    });
    settle(cx);
    let inline = inline(&view, cx);
    assert_eq!(inline.runs().iter().filter(|r| r.atom.is_some()).count(), 1, "atom kept");
    assert_eq!(inline.text().matches('\u{301}').count(), 1, "mark in once");
    assert!(!inline.text().contains('\u{300}'));
}

#[ui::test]
fn compositions_on_grapheme_boundaries_still_replace_themselves(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "\u{ac00}");
    let id = blocks(&view, cx)[0];
    keys(cx, "right");
    view.update_in(cx, |view, window, cx| {
        view.replace_and_mark_text_in_range(None, "\u{314e}", None, window, cx);
        view.replace_and_mark_text_in_range(None, "\u{d558}", None, window, cx);
        view.replace_and_mark_text_in_range(None, "\u{d55c}", None, window, cx);
        assert_eq!(view.marked_text_range(window, cx), Some(1..2));
        view.replace_text_in_range(None, "\u{d55c}", window, cx);
    });
    settle(cx);
    assert_eq!(markdown(&view, cx), "\u{ac00}\u{d55c}\n");
    assert_eq!(selection(&view, cx), Selection::caret(id, 6));
}

#[ui::test]
fn a_range_from_the_platform_that_splits_a_grapheme_changes_nothing(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "e\u{301}a");
    view.update_in(cx, |view, window, cx| {
        view.replace_text_in_range(Some(1..2), "x", window, cx);
        view.replace_and_mark_text_in_range(Some(0..1), "y", None, window, cx);
        assert_eq!(view.marked_text_range(window, cx), None);
        view.replace_text_in_range(Some(1..40), "z", window, cx);
    });
    settle(cx);
    assert_eq!(markdown(&view, cx), "e\u{301}a\n");
}
