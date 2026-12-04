// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Toggles that collapse, callouts, and a table of contents.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, open, selection, settle, type_text};
use editor_gpui::EditorView;
use editor_model::{BlockId, Position, Selection, kinds};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

fn turn_into(
    view: &Entity<EditorView>,
    kind: &'static str,
    level: Option<i64>,
    cx: &mut VisualTestContext,
) {
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.turn_into(kind, level, cx)));
    settle(cx);
}

fn collapsed(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |view, cx| view.state().read(cx).is_collapsed(id))
}

fn drawn(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |view, _| view.leaf_bounds(id).is_some())
}

fn head(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Position {
    selection(view, cx).head().expect("a head")
}

/// A toggle holding one paragraph, with a paragraph after it.
fn toggle_with_child(
    cx: &mut TestAppContext,
) -> (Entity<EditorView>, &mut VisualTestContext, [BlockId; 3]) {
    let (view, cx) = open(cx, "Details\n\nhidden\n\nafter\n");
    let ids = blocks(&view, cx);
    turn_into(&view, kinds::TOGGLE, None, cx);
    keys(cx, "down tab");
    let doc = view.read_with(cx, |view, cx| view.state().read(cx).snapshot());
    assert_eq!(doc.parent(ids[1]), Some(ids[0]), "nested under the toggle");
    (view, cx, [ids[0], ids[1], ids[2]])
}

#[ui::test]
fn a_toggle_hides_its_children_and_the_caret_steps_over_them(cx: &mut TestAppContext) {
    let (view, cx, [toggle, child, after]) = toggle_with_child(cx);
    assert!(drawn(&view, child, cx), "a toggle starts open");
    let before = common::markdown(&view, cx);

    // The key collapses the toggle around the caret, which leaves the
    // hidden child for the end of the toggle's text.
    keys(cx, "secondary-enter");
    assert!(collapsed(&view, toggle, cx));
    assert!(!drawn(&view, child, cx) && drawn(&view, after, cx));
    assert_eq!(head(&view, cx), Position::new(toggle, "Details".len()));
    assert_eq!(common::markdown(&view, cx), before, "collapsing is not an edit");

    // Right and Down go past what is hidden.
    keys(cx, "end right");
    assert_eq!(head(&view, cx).block, after);
    keys(cx, "up end down");
    assert_eq!(head(&view, cx).block, after);

    // Pressing the triangle before the text opens it again.
    let text = view.read_with(cx, |view, _| view.leaf_bounds(toggle)).expect("drawn");
    cx.simulate_click(point(text.left() - px(8.), text.top() + px(4.)), Modifiers::none());
    settle(cx);
    assert!(!collapsed(&view, toggle, cx));
    assert!(drawn(&view, child, cx));
    assert_eq!(head(&view, cx).block, after, "the press moved no caret");
    // And again closes it.
    cx.simulate_click(point(text.left() - px(8.), text.top() + px(4.)), Modifiers::none());
    settle(cx);
    assert!(collapsed(&view, toggle, cx));
}

#[ui::test]
fn whatever_selects_hidden_text_opens_its_toggle(cx: &mut TestAppContext) {
    let (view, cx, [toggle, child, _]) = toggle_with_child(cx);
    keys(cx, "up secondary-enter");
    assert!(collapsed(&view, toggle, cx));
    // The search finds the hidden text and selects it, which shows it.
    keys(cx, "secondary-f");
    type_text(cx, "hidden");
    assert!(!collapsed(&view, toggle, cx));
    assert_eq!(head(&view, cx).block, child);
    assert!(drawn(&view, child, cx));
}

#[ui::test]
fn a_toggle_heading_and_a_callout_draw_their_text(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "Title\n\nnote\n\nplain\n");
    let ids = blocks(&view, cx);
    turn_into(&view, kinds::TOGGLE, Some(2), cx);
    keys(cx, "down");
    turn_into(&view, kinds::CALLOUT, None, cx);
    let bounds = |id| view.read_with(cx, |view, _| view.leaf_bounds(id)).expect("drawn");
    let (title, note, plain) = (bounds(ids[0]), bounds(ids[1]), bounds(ids[2]));
    assert!(title.left() > plain.left(), "the triangle comes before the heading's text");
    assert!(note.left() > plain.left(), "the icon comes before the callout's text");
    assert!(title.size.height > plain.size.height, "drawn as a heading");
    keys(cx, "end");
    type_text(cx, "!");
    let text = view.read_with(cx, |view, cx| {
        view.state().read(cx).snapshot().get(ids[1]).unwrap().content.text().to_owned()
    });
    assert_eq!(text, "note!");
}

#[ui::test]
fn a_table_of_contents_takes_the_caret_to_a_heading(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "# One\n\ntext\n\n## Two\n\nend\n");
    let ids = blocks(&view, cx);
    keys(cx, "document-end enter");
    type_text(cx, "/table of");
    keys(cx, "enter");
    let doc = view.read_with(cx, |view, cx| view.state().read(cx).snapshot());
    assert!(doc.flat().iter().any(|id| doc.get(*id).unwrap().kind.is(kinds::TABLE_OF_CONTENTS)));
    let one = view.read_with(cx, |view, _| view.contents_entry_bounds(ids[0]));
    let two = view.read_with(cx, |view, _| view.contents_entry_bounds(ids[2])).expect("drawn");
    assert!(one.is_some_and(|one| one.top() < two.top() && one.left() < two.left()));
    assert_eq!(view.read_with(cx, |view, _| view.contents_entry_bounds(ids[1])), None);
    let next = *blocks(&view, cx).last().unwrap();
    let next = view.read_with(cx, |view, _| view.leaf_bounds(next)).expect("drawn");
    assert!(two.bottom() <= next.top(), "the entries sit inside their own row");

    cx.simulate_click(two.center(), Modifiers::none());
    settle(cx);
    assert_eq!(selection(&view, cx), Selection::caret(ids[2], 0));
}

#[ui::test]
fn the_block_menu_moves_with_the_arrows_and_enter_does_the_row(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "alpha\n\nbeta\n");
    let ids = blocks(&view, cx);
    let open_menu = |view: &Entity<EditorView>, cx: &mut VisualTestContext| {
        view.update(cx, |view, cx| {
            view.state().update(cx, |s, cx| s.open_block_menu(ids[0], point(px(10.), px(10.)), cx))
        });
        settle(cx);
    };
    let menu = |view: &Entity<EditorView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |view, cx| view.state().read(cx).block_menu().map(|m| m.selected))
    };
    open_menu(&view, cx);
    assert_eq!(menu(&view, cx), Some(None), "no row until a key moves");
    let rows = editor_gpui::block_menu_rows(true);
    keys(cx, "down down");
    assert_eq!(menu(&view, cx), Some(Some(1)));
    keys(cx, "up up");
    assert_eq!(menu(&view, cx), Some(Some(rows.len() - 1)), "round to the last");
    assert_eq!(blocks(&view, cx), ids, "the arrows moved no block and no caret");

    // Up from Copy link to Delete, Move down, Move up and Duplicate.
    keys(cx, "up up up up");
    assert_eq!(rows[menu(&view, cx).unwrap().unwrap()].0, "Duplicate");
    keys(cx, "enter");
    assert_eq!(menu(&view, cx), None, "Enter does the row and closes the menu");
    assert_eq!(blocks(&view, cx).len(), 3);

    // Enter with no row moved to only closes it.
    open_menu(&view, cx);
    keys(cx, "enter");
    assert_eq!(menu(&view, cx), None);
    assert_eq!(blocks(&view, cx).len(), 3);
}
