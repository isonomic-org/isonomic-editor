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
