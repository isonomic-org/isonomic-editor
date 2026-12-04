// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text color from the format toolbar's row of swatches.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, open, settle, type_text};
use editor_gpui::{EditorView, FormatButton, TEXT_COLORS};
use editor_model::{BlockId, Content};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

fn color_at(
    view: &Entity<EditorView>,
    id: BlockId,
    at: usize,
    cx: &mut VisualTestContext,
) -> Option<String> {
    view.read_with(cx, |view, cx| match &view.state().read(cx).snapshot().get(id)?.content {
        Content::Inline(text) => text.marks_at(at).color.clone(),
        _ => None,
    })
}

fn palette_open(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |view, _| view.color_palette_open())
}

fn press(view: &Entity<EditorView>, button: FormatButton, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        view.update(cx, |view, cx| view.press_format_button(button, window, cx));
    });
    settle(cx);
}

#[ui::test]
fn the_toolbar_colors_text_and_takes_the_color_away(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "alpha beta\n");
    let id = blocks(&view, cx)[0];
    keys(cx, "shift-end");
    assert!(!palette_open(&view, cx));
    assert_eq!(view.read_with(cx, |view, _| view.color_palette_bounds()), None);

    press(&view, FormatButton::Color, cx);
    assert!(palette_open(&view, cx), "the Color button opens the row");
    let row = view.read_with(cx, |view, _| view.color_palette_bounds()).expect("drawn");
    let bar = view.read_with(cx, |view, _| view.format_toolbar_bounds()).expect("drawn");
    assert!(bar.contains(&row.center()), "inside the toolbar, under its buttons");

    // A color from the row, then another over it, one undo step each.
    view.update(cx, |view, cx| view.press_color(Some(TEXT_COLORS[0]), cx));
    settle(cx);
    assert_eq!(color_at(&view, id, 3, cx).as_deref(), Some(TEXT_COLORS[0]));
    assert!(!palette_open(&view, cx), "choosing closes the row");
    assert!(
        view.read_with(cx, |view, _| view.format_toolbar_bounds()).is_some(),
        "the toolbar stays"
    );
    view.update(cx, |view, cx| view.press_color(Some("blue"), cx));
    settle(cx);
    assert_eq!(color_at(&view, id, 3, cx).as_deref(), Some("blue"));

    // The first swatch, None, takes the color away; click it as a
    // person would.
    press(&view, FormatButton::Color, cx);
    let row = view.read_with(cx, |view, _| view.color_palette_bounds()).expect("drawn");
    cx.simulate_click(point(row.left() + px(8.), row.center().y), Modifiers::none());
    settle(cx);
    assert_eq!(color_at(&view, id, 3, cx), None);
    assert!(!palette_open(&view, cx));
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.undo(cx)));
    settle(cx);
    assert_eq!(color_at(&view, id, 3, cx).as_deref(), Some("blue"));

    // The row closes with the toolbar.
    press(&view, FormatButton::Color, cx);
    keys(cx, "right");
    assert!(!palette_open(&view, cx));
}

#[ui::test]
fn at_a_caret_the_color_is_for_what_is_typed_next(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "alpha\n");
    let id = blocks(&view, cx)[0];
    keys(cx, "end");
    view.update(cx, |view, cx| view.press_color(Some("green"), cx));
    settle(cx);
    type_text(cx, "!");
    assert_eq!(color_at(&view, id, 6, cx).as_deref(), Some("green"));
    assert_eq!(color_at(&view, id, 5, cx), None);
}

#[ui::test]
fn a_color_this_view_does_not_know_draws_as_text(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "alpha\n");
    keys(cx, "shift-end");
    view.update(cx, |view, cx| view.press_color(Some("ultraviolet"), cx));
    settle(cx);
    let id = blocks(&view, cx)[0];
    assert_eq!(color_at(&view, id, 3, cx).as_deref(), Some("ultraviolet"), "kept as it came");
    // Drawing it is no panic, and the rows still lay out.
    assert!(
        view.read_with(cx, |view, _| view.caret_point(editor_model::Position::new(id, 2)))
            .is_some()
    );
}

fn shared(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |view, cx| view.shared_color(cx))
}

#[ui::test]
fn text_in_two_colors_shows_no_swatch_as_on(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "alpha beta\n");
    keys(cx, "shift-end");
    view.update(cx, |view, cx| view.press_color(Some("red"), cx));
    settle(cx);
    assert_eq!(shared(&view, cx).as_deref(), Some("red"));

    // "beta" turns blue: across both words no color is shared.
    keys(cx, "end shift-word-left");
    view.update(cx, |view, cx| view.press_color(Some("blue"), cx));
    settle(cx);
    assert_eq!(shared(&view, cx).as_deref(), Some("blue"));
    keys(cx, "home shift-end");
    assert_eq!(shared(&view, cx), None, "red and blue");
    press(&view, FormatButton::Color, cx);
    assert!(palette_open(&view, cx), "the row still opens over mixed colors");

    // Colored in part: none either.
    keys(cx, "end shift-word-left");
    view.update(cx, |view, cx| view.press_color(None, cx));
    settle(cx);
    keys(cx, "home shift-end");
    assert_eq!(shared(&view, cx), None, "red and no color");
}

fn highlight_at(
    view: &Entity<EditorView>,
    id: BlockId,
    at: usize,
    cx: &mut VisualTestContext,
) -> Option<String> {
    view.read_with(cx, |view, cx| match &view.state().read(cx).snapshot().get(id)?.content {
        Content::Inline(text) => text.marks_at(at).highlight.clone(),
        _ => None,
    })
}

#[ui::test]
fn highlighting_keeps_a_named_highlight(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "alpha beta\n");
    let id = blocks(&view, cx)[0];
    // A yellow highlight, as another editor or an import would leave.
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            let selection = editor_model::Selection::range(id, 0, 5);
            let doc = state.snapshot();
            let tx = editor_commands::toggle_mark(
                &doc,
                &selection,
                editor_model::MarkKind::Highlight,
                Some("yellow"),
            )
            .expect("a transaction");
            state.store_mut().apply(&tx, None).expect("applies");
            state.refresh(cx);
        })
    });
    settle(cx);
    keys(cx, "home shift-end secondary-shift-h");
    assert_eq!(highlight_at(&view, id, 2, cx).as_deref(), Some("yellow"), "kept");
    assert_eq!(highlight_at(&view, id, 7, cx).as_deref(), Some(editor_model::DEFAULT_HIGHLIGHT));
    keys(cx, "secondary-shift-h");
    assert_eq!(highlight_at(&view, id, 2, cx), None, "a second press takes all of it away");
    assert_eq!(highlight_at(&view, id, 7, cx), None);
}
