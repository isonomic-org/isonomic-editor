// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the editor tells assistive technology (B15): each row's role
//! and name, the menus' items, and the messages it says when blocks
//! move or change type.

extern crate ui as gpui;

mod common;

use common::{keys, open, settle};
use editor_gpui::{EditorState, EditorView};
use editor_model::Selection;
use ui::base::test_support::{ElementSnapshot, snapshots};
use ui::{Context, Entity, Role, VisualTestContext};

const TEXT: &str =
    "# Plan\n\nFirst the milk.\n\n- one\n- two\n\n1. first\n2. second\n\n- [x] done\n\n> said\n";

fn drawn(cx: &mut VisualTestContext) -> Vec<ElementSnapshot> {
    cx.update(|window, _| snapshots(window))
}

/// The names of the elements of `role`, top to bottom.
fn named(cx: &mut VisualTestContext, role: Role) -> Vec<String> {
    let mut found: Vec<ElementSnapshot> =
        drawn(cx).into_iter().filter(|seen| seen.role() == Some(role)).collect();
    found.sort_by(|a, b| a.bounds().origin.y.partial_cmp(&b.bounds().origin.y).unwrap());
    found.iter().map(|seen| seen.label().unwrap_or("").to_owned()).collect()
}

fn said(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Option<(u64, String)> {
    view.read_with(cx, |view, cx| {
        let said = view.state().read(cx).announcement()?;
        Some((said.serial(), said.text().to_owned()))
    })
}

fn state<R>(
    view: &Entity<EditorView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut EditorState, &mut Context<EditorState>) -> R,
) -> R {
    let out = view.update(cx, |view, cx| view.state().update(cx, f));
    settle(cx);
    out
}

#[ui::test]
fn every_row_has_a_role_and_a_name(cx: &mut gpui::TestAppContext) {
    let (_, cx) = open(cx, TEXT);
    assert_eq!(named(cx, Role::Heading), ["Plan"]);
    assert_eq!(named(cx, Role::Paragraph), ["First the milk."]);
    assert_eq!(named(cx, Role::ListItem), ["one", "two", "first", "second"]);
    assert_eq!(named(cx, Role::CheckBox), ["done"]);
    assert_eq!(named(cx, Role::Blockquote), ["said"]);
}

#[ui::test]
fn a_rows_name_follows_its_text(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, TEXT);
    let first = state(&view, cx, |s, _| s.snapshot().flat()[1]);
    state(&view, cx, |s, cx| {
        s.select(Selection::caret(first, 0), cx);
        s.insert_text("Get ", cx);
    });
    assert_eq!(named(cx, Role::Paragraph), ["Get First the milk."]);
}

#[ui::test]
fn moves_and_conversions_are_said(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, TEXT);
    assert_eq!(said(&view, cx), None);
    let first = state(&view, cx, |s, _| s.snapshot().flat()[1]);
    state(&view, cx, |s, cx| s.select(Selection::caret(first, 0), cx));
    state(&view, cx, |s, cx| assert!(s.move_blocks(true, cx)));
    assert_eq!(said(&view, cx).unwrap().1, "Moved 1 block down");
    state(&view, cx, |s, cx| assert!(s.turn_into(editor_model::kinds::HEADING, Some(2), cx)));
    assert_eq!(said(&view, cx).unwrap().1, "Turned into heading 2");
    assert_eq!(named(cx, Role::Status), ["Turned into heading 2"], "drawn as a live region");
    // The same words twice are two messages.
    let (serial, _) = said(&view, cx).unwrap();
    state(&view, cx, |s, cx| assert!(s.turn_into(editor_model::kinds::HEADING, Some(3), cx)));
    state(&view, cx, |s, cx| assert!(s.turn_into(editor_model::kinds::HEADING, Some(2), cx)));
    assert_eq!(said(&view, cx).unwrap(), (serial + 2, "Turned into heading 2".to_owned()));
    // A move that cannot happen says nothing.
    let top = state(&view, cx, |s, _| s.snapshot().flat()[0]);
    state(&view, cx, |s, cx| s.select(Selection::caret(top, 0), cx));
    state(&view, cx, |s, cx| assert!(!s.move_blocks(false, cx)));
    assert_eq!(said(&view, cx).unwrap().0, serial + 2);
}

#[ui::test]
fn the_insert_menu_is_a_menu_of_items(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, "Text\n");
    keys(cx, "end enter");
    common::type_text(cx, "/");
    let items = named(cx, Role::MenuItem);
    assert!(items.len() > 3, "{items:?}");
    assert_eq!(named(cx, Role::Menu), ["Insert"]);
    let selected: Vec<bool> = drawn(cx)
        .into_iter()
        .filter(|seen| seen.role() == Some(Role::MenuItem))
        .map(|seen| seen.selected() == Some(true))
        .collect();
    assert_eq!(selected.iter().filter(|on| **on).count(), 1);
    let (_, text) = said(&view, cx).unwrap();
    assert_eq!(text, format!("Insert menu, {} choices", items.len()));
}

#[ui::test]
fn find_results_are_said(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, "A fox.\n\nA second fox.\n\nNo animal.\n\nThe last fox.\n");
    let first = state(&view, cx, |s, _| s.snapshot().flat()[0]);
    state(&view, cx, |s, cx| s.select(Selection::caret(first, 0), cx));
    state(&view, cx, |s, cx| s.find("fox", cx));
    assert_eq!(said(&view, cx).unwrap().1, "1 of 3");
    assert_eq!(named(cx, Role::Status), ["1 of 3"], "drawn as a live region");
    state(&view, cx, |s, cx| s.find_next(true, cx));
    assert_eq!(said(&view, cx).unwrap().1, "2 of 3");
    state(&view, cx, |s, cx| s.find_next(false, cx));
    assert_eq!(said(&view, cx).unwrap().1, "1 of 3");

    // Nothing found is said, and said again when asked again.
    state(&view, cx, |s, cx| s.find("wolf", cx));
    let (serial, text) = said(&view, cx).unwrap();
    assert_eq!(text, "No matches");
    state(&view, cx, |s, cx| s.find_next(true, cx));
    assert_eq!(said(&view, cx).unwrap(), (serial + 1, "No matches".to_owned()));

    // An empty query says nothing, and neither does typing in the text.
    state(&view, cx, |s, cx| s.find("", cx));
    assert_eq!(said(&view, cx).unwrap().0, serial + 1);
    state(&view, cx, |s, cx| s.find("fox", cx));
    let before = said(&view, cx);
    state(&view, cx, |s, cx| s.insert_text("cat", cx));
    assert_eq!(said(&view, cx), before);

    // Replacing says what is left, or how many were replaced.
    state(&view, cx, |s, cx| s.find("fox", cx));
    state(&view, cx, |s, cx| assert!(s.replace_found("cat", cx)));
    assert_eq!(said(&view, cx).unwrap().1, "1 of 1");
    state(&view, cx, |s, cx| assert_eq!(s.replace_all_found("cat", cx), 1));
    assert_eq!(said(&view, cx).unwrap().1, "Replaced 1 match");
}

#[ui::test]
fn a_background_search_says_its_result_when_done(cx: &mut gpui::TestAppContext) {
    let text: String = (0..3_000).map(|at| format!("Paragraph {at} has a fox.\n\n")).collect();
    let (view, cx) = open(cx, &text);
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.find("fox", cx)));
    let near = editor_gpui::FIND_NEAR;
    assert_eq!(said(&view, cx).unwrap().1, format!("1 of {near}, searching"));
    settle(cx);
    assert_eq!(said(&view, cx).unwrap().1, "1 of 3000");
}

/// The names of the text fields: at most the one that holds the caret.
fn fields(cx: &mut VisualTestContext) -> Vec<String> {
    named(cx, Role::MultilineTextInput)
}

#[ui::test]
fn the_text_with_the_caret_is_a_field(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, TEXT);
    let flat = state(&view, cx, |s, _| s.snapshot().flat());
    let focused = |view: &Entity<EditorView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |view, cx| {
            let state = view.state().read(cx);
            editor_gpui::focused_text(&state.snapshot(), state.selection())
        })
    };
    state(&view, cx, |s, cx| s.select(Selection::caret(flat[0], 2), cx));
    assert_eq!(fields(cx), ["heading 1"]);
    let text = focused(&view, cx).unwrap();
    assert_eq!((text.text.as_str(), text.anchor, text.head), ("Plan", 2, 2));

    // A selection across blocks is told as far as the text it ends in.
    let across = |from, to| Selection::Text { anchor: from, head: to };
    let (top, below) =
        (editor_model::Position::new(flat[0], 1), editor_model::Position::new(flat[1], 5));
    state(&view, cx, |s, cx| s.select(across(top, below), cx));
    assert_eq!(fields(cx), ["text"]);
    let text = focused(&view, cx).unwrap();
    assert_eq!((text.text.as_str(), text.anchor, text.head), ("First the milk.", 0, 5));
    state(&view, cx, |s, cx| s.select(across(below, top), cx));
    let text = focused(&view, cx).unwrap();
    assert_eq!((text.text.as_str(), text.anchor, text.head), ("Plan", 4, 1));

    // Whole blocks: no text has the caret.
    state(&view, cx, |s, cx| s.select(Selection::Blocks(vec![flat[1]]), cx));
    assert!(fields(cx).is_empty());
}

#[ui::test]
fn a_cell_with_the_caret_is_a_field(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, "| a | b |\n|---|---|\n| cow | d |\n");
    state(&view, cx, |s, cx| {
        let doc = s.snapshot();
        let id = doc.flat()[0];
        let table = editor_commands::table_of(&doc, id).unwrap();
        let cell = editor_model::CellKey::new(table.rows()[1], table.columns()[0].id);
        s.select(Selection::cell_caret(id, cell, 1), cx);
    });
    assert_eq!(fields(cx), ["table cell"]);
}

#[ui::test]
fn an_open_menu_is_followed_in_place_of_the_text(cx: &mut gpui::TestAppContext) {
    let (_, cx) = open(cx, "Text\n");
    keys(cx, "end enter");
    assert_eq!(fields(cx).len(), 1);
    common::type_text(cx, "/");
    assert!(fields(cx).is_empty());
    keys(cx, "escape");
    assert_eq!(fields(cx).len(), 1);
}

#[ui::test]
fn the_block_menu_announces_each_focused_row(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, "Text\n");
    keys(cx, "secondary-/");
    let rows = state(&view, cx, |s, _| s.open_block_menu_rows());
    assert_eq!(said(&view, cx).unwrap().1, format!("Block menu, {}", rows[0].0));
    keys(cx, "down");
    assert_eq!(said(&view, cx).unwrap().1, rows[1].0.to_string());
    keys(cx, "up");
    assert_eq!(said(&view, cx).unwrap().1, rows[0].0.to_string());
}

#[ui::test]
fn the_focused_field_keeps_layout_bounds_as_text_changes(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, "abc\n");
    for stroke in ["right", "shift-right", "x"] {
        keys(cx, stroke);
        let field = drawn(cx)
            .into_iter()
            .find(|node| node.role() == Some(Role::MultilineTextInput))
            .expect("focused text field");
        let size = field.bounds().size;
        assert!(size.width > ui::px(0.) && size.height > ui::px(0.));
    }
    assert_eq!(common::markdown(&view, cx), "axc\n");
}
