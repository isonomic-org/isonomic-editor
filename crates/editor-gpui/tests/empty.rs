// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Empty blocks of every text type: each still has a line, a caret and a
//! place to click, with nothing drawn in it and nothing added to the
//! document.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, markdown, open, selection, settle, type_text};
use editor_gpui::EditorView;
use editor_model::{Position, Selection};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

fn turn(cx: &mut VisualTestContext, digit: u8) {
    let word = if cfg!(target_os = "macos") { "cmd-alt" } else { "ctrl-alt" };
    keys(cx, &format!("{word}-{digit}"));
}

/// From the start of a block's leaf to the end of whatever it holds.
fn width(
    view: &Entity<EditorView>,
    cx: &mut VisualTestContext,
    id: editor_model::BlockId,
) -> ui::Pixels {
    let (start, end) = view.read_with(cx, |view, _| {
        (view.caret_point(Position::new(id, 0)), view.caret_point(Position::new(id, 999)))
    });
    end.expect("an end caret").x - start.expect("a start caret").x
}

#[ui::test]
fn every_empty_text_block_has_a_line_and_a_caret(cx: &mut TestAppContext) {
    // Text, headings 1 to 3, to-do, bulleted, numbered, quote, code.
    for digit in 0..=8u8 {
        let (view, cx) = open(cx, "Above\n\nBelow\n");
        keys(cx, "document-start end enter");
        let ids = blocks(&view, cx);
        let id = ids[1];
        assert_eq!(selection(&view, cx), Selection::caret(id, 0), "type {digit}");
        if digit != 0 {
            turn(cx, digit);
        }
        // Move the caret away, so no hint is drawn in the block.
        keys(cx, "down");
        settle(cx);

        let bounds = view.read_with(cx, |view, _| view.leaf_bounds(id));
        let bounds = bounds.unwrap_or_else(|| panic!("type {digit}: the empty block has a leaf"));
        assert!(bounds.size.height > px(0.), "type {digit}: it has a line: {bounds:?}");
        assert_eq!(width(&view, cx, id), px(0.), "type {digit}: nothing is drawn in it");

        // A click anywhere on its line puts the caret at its start.
        cx.simulate_click(
            bounds.origin + point(px(40.), bounds.size.height / 2.),
            Modifiers::none(),
        );
        settle(cx);
        assert_eq!(selection(&view, cx), Selection::caret(id, 0), "type {digit}");
        keys(cx, "end right");
        let after = selection(&view, cx);
        assert_ne!(
            after,
            Selection::caret(id, 1),
            "type {digit}: no hidden character to step over"
        );

        // Typing goes into the block, and only what was typed is saved.
        keys(cx, "up");
        let back = blocks(&view, cx);
        assert!(back.contains(&id), "type {digit}");
        cx.simulate_click(
            bounds.origin + point(px(4.), bounds.size.height / 2.),
            Modifiers::none(),
        );
        settle(cx);
        type_text(cx, "x");
        let saved = markdown(&view, cx);
        assert!(saved.contains('x'), "type {digit}: {saved:?}");
        assert!(!saved.contains('\u{200B}'), "type {digit}: {saved:?}");
    }
}

#[ui::test]
fn an_empty_block_of_any_text_type_says_what_it_is(cx: &mut TestAppContext) {
    // Headings 1 to 3, to-do, bulleted, numbered, quote. Code draws its
    // own leaf and says nothing.
    for digit in 1..=7u8 {
        let (view, cx) = open(cx, "Above\n\nBelow\n");
        keys(cx, "document-start end enter");
        let id = blocks(&view, cx)[1];
        turn(cx, digit);
        settle(cx);
        assert!(width(&view, cx, id) > px(10.), "type {digit}: the hint is drawn");
        let block =
            view.read_with(cx, |view, cx| view.state().read(cx).snapshot().get(id).cloned());
        let hint = editor_gpui::hint_for(&block.expect("the block"));
        assert!(
            hint.is_some_and(|hint| hint != editor_gpui::PLACEHOLDER),
            "type {digit}: {hint:?}"
        );
        assert_eq!(
            markdown(&view, cx).matches(hint.unwrap()).count(),
            0,
            "type {digit}: not saved"
        );
        keys(cx, "down");
        settle(cx);
        assert_eq!(width(&view, cx, id), px(0.), "type {digit}: only with the caret");
    }
}
