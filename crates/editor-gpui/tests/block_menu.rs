// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The handle beside each row and the block menu it opens.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, markdown, open, selection, settle};
use editor_gpui::{BlockAction, EditorView, turn_into_entries};
use editor_model::{BlockId, Position, Selection};
use ui::{Entity, Modifiers, Pixels, Point, VisualTestContext, point, px};

/// Where a row's handle sits: in the space left of its text.
fn handle_of(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) -> Point<Pixels> {
    let text = view.read_with(cx, |view, _| view.caret_point(Position::new(id, 0))).unwrap();
    text + point(px(-12.), px(8.))
}

fn press_handle(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) {
    let at = handle_of(view, id, cx);
    cx.simulate_click(at, Modifiers::none());
    settle(cx);
}

fn choose(view: &Entity<EditorView>, action: BlockAction, cx: &mut VisualTestContext) {
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.choose_block_action(action, cx));
    });
    settle(cx);
}

fn menu_open(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |view, cx| view.state().read(cx).block_menu().is_some())
}

#[ui::test]
fn the_handle_selects_its_block_and_opens_the_menu(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, "alpha\n\nbeta\n");
    let ids = blocks(&view, cx);
    press_handle(&view, ids[1], cx);
    assert!(menu_open(&view, cx), "pressing the handle opens the menu");
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![ids[1]]));
    assert!(view.read_with(cx, |view, _| view.block_menu_bounds()).is_some(), "it is drawn");
    assert_eq!(markdown(&view, cx), "alpha\n\nbeta\n", "opening it changes nothing");

    keys(cx, "escape");
    assert!(!menu_open(&view, cx), "Escape closes it");

    press_handle(&view, ids[0], cx);
    let text = view.read_with(cx, |view, _| view.caret_point(Position::new(ids[1], 2))).unwrap();
    cx.simulate_click(text + point(px(1.), px(4.)), Modifiers::none());
    settle(cx);
    assert!(!menu_open(&view, cx), "a press elsewhere closes it");
}

#[ui::test]
fn the_menu_turns_duplicates_moves_and_deletes(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, "alpha\n\nbeta\n");
    let ids = blocks(&view, cx);
    let heading = turn_into_entries().iter().position(|entry| entry.title == "Heading 1").unwrap();

    press_handle(&view, ids[1], cx);
    choose(&view, BlockAction::TurnInto(heading), cx);
    assert_eq!(markdown(&view, cx), "alpha\n\n# beta\n");
    assert!(!menu_open(&view, cx), "choosing closes the menu");

    press_handle(&view, ids[0], cx);
    choose(&view, BlockAction::Duplicate, cx);
    assert_eq!(markdown(&view, cx), "alpha\n\nalpha\n\n# beta\n");
    let copy = blocks(&view, cx)[1];
    assert!(!ids.contains(&copy), "the copy is a block of its own");
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![copy]), "and comes out selected");

    press_handle(&view, ids[1], cx);
    choose(&view, BlockAction::MoveUp, cx);
    assert_eq!(markdown(&view, cx), "alpha\n\n# beta\n\nalpha\n");

    press_handle(&view, copy, cx);
    choose(&view, BlockAction::Delete, cx);
    assert_eq!(markdown(&view, cx), "alpha\n\n# beta\n");
    keys(cx, "secondary-z");
    assert_eq!(markdown(&view, cx), "alpha\n\n# beta\n\nalpha\n", "one undo step brings it back");
}

#[ui::test]
fn copy_link_puts_a_link_to_the_block_on_the_clipboard(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, "alpha\n\nbeta\n");
    let ids = blocks(&view, cx);
    press_handle(&view, ids[1], cx);
    // The row is the last of the menu; click it as a person would.
    let menu = view.read_with(cx, |view, _| view.block_menu_bounds()).expect("drawn");
    cx.simulate_click(point(menu.center().x, menu.bottom() - px(12.)), Modifiers::none());
    settle(cx);
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied, Some(editor_gpui::block_link(ids[1])));
    assert_eq!(copied.unwrap(), format!("#block-{:032x}", ids[1].0));
    assert!(!menu_open(&view, cx), "choosing closes the menu");
    assert_eq!(markdown(&view, cx), "alpha\n\nbeta\n", "the document is unchanged");
}
