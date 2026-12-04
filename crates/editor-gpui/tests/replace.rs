// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Replacing from the search bar, highlighting from the toolbar, and
//! pasting as plain text, in a headless window.

extern crate ui as gpui;

mod common;

use common::{keys, markdown, open, settle, type_text};
use editor_gpui::{EditorView, FormatButton, ReplaceButton};
use editor_model::{InlineText, Intent, MarkKind, Op, Transaction};
use ui::{ClipboardItem, Entity, Modifiers, TestAppContext, VisualTestContext};

const TEXT: &str = "the cat and the dog\n\nthen the end\n";

fn found(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Option<(Option<usize>, usize)> {
    view.read_with(cx, |view, cx| {
        let find = view.state().read(cx).found()?;
        Some((find.current(), find.matches().len()))
    })
}

fn replace_with(view: &Entity<EditorView>, text: &str, cx: &mut VisualTestContext) {
    view.update_in(cx, |view, window, cx| view.set_replacement(text, window, cx));
    settle(cx);
}

fn click(view: &Entity<EditorView>, button: ReplaceButton, cx: &mut VisualTestContext) {
    let bounds = view.read_with(cx, |view, _| view.replace_button_bounds(button));
    let bounds = bounds.expect("the button is drawn while the bar is open");
    cx.simulate_click(bounds.center(), Modifiers::none());
    settle(cx);
}

#[ui::test]
fn the_search_bar_replaces_one_match_then_all(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, TEXT);
    keys(cx, "secondary-f");
    type_text(cx, "the");
    assert_eq!(found(&view, cx), Some((Some(0), 4)));
    replace_with(&view, "a", cx);

    // Replace changes the selected match and goes on to the next.
    click(&view, ReplaceButton::One, cx);
    assert_eq!(markdown(&view, cx), "a cat and the dog\n\nthen the end\n");
    assert_eq!(found(&view, cx), Some((Some(0), 3)), "the next match is now the first");

    // Replace all changes the rest, and one undo takes them back.
    click(&view, ReplaceButton::All, cx);
    assert_eq!(markdown(&view, cx), "a cat and a dog\n\nan a end\n");
    assert_eq!(found(&view, cx), Some((None, 0)));
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.undo(cx)));
    settle(cx);
    assert_eq!(markdown(&view, cx), "a cat and the dog\n\nthen the end\n");

    // With the caret moved off the match, Replace selects the next
    // match from the caret first and changes nothing.
    view.update(cx, |view, cx| {
        let first = view.state().read(cx).snapshot().flat()[0];
        let caret = editor_model::Selection::caret(first, 0);
        view.state().update(cx, |state, cx| state.select(caret, cx));
    });
    settle(cx);
    click(&view, ReplaceButton::One, cx);
    assert_eq!(markdown(&view, cx), "a cat and the dog\n\nthen the end\n", "nothing yet");
    assert_eq!(found(&view, cx), Some((Some(0), 3)));
    click(&view, ReplaceButton::One, cx);
    assert_eq!(markdown(&view, cx), "a cat and a dog\n\nthen the end\n");

    // The view's own call does what the button does.
    view.update(cx, |view, cx| view.press_replace_button(ReplaceButton::One, cx));
    settle(cx);
    assert_eq!(markdown(&view, cx), "a cat and a dog\n\nan the end\n");

    keys(cx, "escape");
    assert_eq!(found(&view, cx), None);
    assert_eq!(view.read_with(cx, |view, _| view.replace_button_bounds(ReplaceButton::One)), None);
}

#[ui::test]
fn the_toolbar_and_its_key_highlight(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "alpha beta\n");
    keys(cx, "shift-end");
    view.update_in(cx, |view, window, cx| {
        view.press_format_button(FormatButton::Mark(MarkKind::Highlight), window, cx)
    });
    settle(cx);
    assert_eq!(markdown(&view, cx), "==alpha beta==\n");
    keys(cx, "secondary-shift-h");
    assert_eq!(markdown(&view, cx), "alpha beta\n", "a second press takes it away");

    // At a caret, the key highlights what is typed next.
    keys(cx, "end secondary-shift-h");
    type_text(cx, "!");
    assert_eq!(markdown(&view, cx), "alpha beta==!==\n");
}

#[ui::test]
fn paste_as_plain_text_reads_no_markdown(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "start\n");
    keys(cx, "end");
    cx.write_to_clipboard(ClipboardItem::new_string(" **x** and `y`".to_owned()));
    keys(cx, "secondary-shift-v");
    let text = view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        doc.get(doc.flat()[0]).unwrap().content.text().to_owned()
    });
    assert_eq!(text, "start **x** and `y`");
    // The ordinary paste still reads Markdown.
    keys(cx, "secondary-v");
    assert_eq!(
        markdown(&view, cx),
        "start \\*\\*x\\*\\* and \\`y\\`**x** and `y`\n",
        "Markdown trims the space before it"
    );
}

#[ui::test]
fn replace_all_counts_only_what_it_replaced(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, TEXT);
    keys(cx, "secondary-f");
    type_text(cx, "the");
    assert_eq!(found(&view, cx), Some((Some(0), 4)));

    // The first block shrinks behind the search's back, so its two
    // matches lie past its text and cannot be replaced.
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, _| {
            let first = state.snapshot().flat()[0];
            let mut tx = Transaction::new(Intent::Command);
            tx.ops.push(Op::ReplaceText { id: first, range: 0..19, with: InlineText::plain("x") });
            state.store_mut().apply(&tx, None).expect("the change applies");
        })
    });
    let replaced = view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.replace_all_found("a", cx))
    });
    assert_eq!(replaced, 2, "the two matches that were still there");
    assert_eq!(markdown(&view, cx), "x\n\nan a end\n");

    // With nothing left to find, nothing is replaced.
    let replaced = view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.replace_all_found("a", cx))
    });
    assert_eq!(replaced, 0);
}

#[ui::test]
fn enter_in_the_replace_field_replaces(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, TEXT);
    keys(cx, "secondary-f");
    type_text(cx, "the");
    view.update_in(cx, |view, window, cx| view.focus_replacement(window, cx));
    settle(cx);
    type_text(cx, "a");
    assert_eq!(view.read_with(cx, |view, cx| view.replacement(cx)), "a");
    assert_eq!(markdown(&view, cx), TEXT, "typing in the field changes nothing");

    keys(cx, "enter");
    assert_eq!(markdown(&view, cx), "a cat and the dog\n\nthen the end\n");
    assert_eq!(found(&view, cx), Some((Some(0), 3)), "the next match is selected");
    keys(cx, "enter");
    assert_eq!(markdown(&view, cx), "a cat and a dog\n\nthen the end\n");
    // The keyboard stays in the field, so the text gets no newline.
    assert_eq!(view.read_with(cx, |view, cx| view.replacement(cx)), "a");
}
