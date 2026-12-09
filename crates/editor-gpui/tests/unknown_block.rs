// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The unknown block in the window: one row that names its type, which
//! a press selects whole, that takes no typing and no conversion, and
//! whose children stay ordinary text.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, markdown, open, selection, settle, type_text};
use editor_gpui::{EditorView, block_menu_rows, unknown_first_line};
use editor_model::{BlockId, Position, Selection, kinds};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

/// `before`, an `acme.poll` holding the paragraph `inside`, `after`.
const DOC: &str = concat!(
    "before\n\n",
    "```isonomic:acme.poll\n",
    r#"{"children":[{"children":[],"content":{"text":"inside"},"id":"0000000000000000000000000000000b","props":{},"tunes":{},"type":"paragraph"}],"content":{"text":"Lunch? where\nsecond"},"id":"0000000000000000000000000000000a","props":{"options":["a","b"]},"tunes":{},"type":"acme.poll"}"#,
    "\n```\n\n",
    "after\n",
);

/// The window's blocks: before, poll, inside, after.
fn ids(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> [BlockId; 4] {
    let all = blocks(view, cx);
    assert_eq!(all.len(), 4, "{all:?}");
    [all[0], all[1], all[2], all[3]]
}

fn kind(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |view, cx| {
        view.state().read(cx).snapshot().get(id).unwrap().kind.as_str().to_owned()
    })
}

fn text(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |view, cx| {
        view.state().read(cx).snapshot().get(id).unwrap().content.text().to_owned()
    })
}

/// A press a few pixels into the row of `id`, past its handle.
fn press_row(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) {
    let (row, start) = view.read_with(cx, |view, _| view.row_start(id)).expect("a row");
    cx.simulate_click(point(start + px(8.), row.center().y), Modifiers::none());
    settle(cx);
}

#[ui::test]
fn an_unknown_block_is_one_row_with_its_children_drawn_as_text(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, DOC);
    let [before, poll, inside, after] = ids(&view, cx);
    assert_eq!(kind(&view, poll, cx), "acme.poll");
    view.read_with(cx, |view, _| {
        assert!(view.row_bounds(poll).is_some(), "its row is drawn");
        assert!(view.leaf_bounds(poll).is_none(), "with no text to put a caret in");
        for id in [before, inside, after] {
            assert!(view.leaf_bounds(id).is_some(), "the rest is text");
        }
    });
    let shown = view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        unknown_first_line(doc.get(poll).unwrap())
    });
    assert_eq!(shown.as_deref(), Some("Lunch? where"), "the first line of its text");

    // Its child is ordinary text.
    let end = Position::new(inside, "inside".len());
    let at = view.read_with(cx, |view, _| view.caret_point(end)).expect("drawn");
    cx.simulate_click(at + point(px(1.), px(4.)), Modifiers::none());
    settle(cx);
    type_text(cx, "!");
    assert_eq!(text(&view, inside, cx), "inside!");
    assert_eq!(text(&view, poll, cx), "Lunch? where\nsecond");
}

#[ui::test]
fn a_press_selects_it_whole_and_typing_changes_nothing(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, DOC);
    let [_, poll, ..] = ids(&view, cx);
    let before = markdown(&view, cx);
    press_row(&view, poll, cx);
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![poll]));
    type_text(cx, "typed");
    keys(cx, "enter");
    assert_eq!(markdown(&view, cx), before, "no typing reaches into it");
    // No turning it into another type, by key or by its menu.
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| assert!(!state.turn_into(kinds::HEADING, Some(1), cx)))
    });
    assert_eq!(kind(&view, poll, cx), "acme.poll");
    view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        let rows = block_menu_rows(doc.registry(), doc.edits_text(poll));
        assert!(
            rows.iter().all(|(_, action)| !matches!(action, editor_gpui::BlockAction::TurnInto(_)))
        );
        assert!(rows.iter().any(|(title, _)| *title == "Duplicate"));
    });
    // Backspace deletes it, what is nested in it too; undo brings it
    // back as it was.
    keys(cx, "backspace");
    assert_eq!(blocks(&view, cx).len(), 2);
    keys(cx, "secondary-z");
    assert_eq!(markdown(&view, cx), before);
}

#[ui::test]
fn the_caret_steps_over_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, DOC);
    let [before, poll, inside, after] = ids(&view, cx);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.select(Selection::caret(before, 6), cx))
    });
    keys(cx, "right");
    assert_eq!(selection(&view, cx), Selection::caret(inside, 0));
    keys(cx, "left");
    assert_eq!(selection(&view, cx), Selection::caret(before, 6));
    keys(cx, "down");
    assert_eq!(selection(&view, cx).head().map(|head| head.block), Some(inside));
    keys(cx, "up");
    assert_eq!(selection(&view, cx).head().map(|head| head.block), Some(before));
    view.update(cx, |view, cx| {
        let across =
            Selection::Text { anchor: Position::new(before, 3), head: Position::new(after, 2) };
        view.state().update(cx, |state, cx| state.select(across, cx))
    });
    // A text selection that crosses it takes it whole.
    let copied = view.read_with(cx, |view, cx| view.state().read(cx).copy()).unwrap_or_default();
    assert!(copied.contains("```isonomic:acme.poll"), "{copied}");
    // A caret put into it by hand is moved back onto text.
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.select(Selection::caret(poll, 0), cx))
    });
    assert_ne!(selection(&view, cx).head().map(|head| head.block), Some(poll));
}

#[ui::test]
fn find_skips_it_and_copy_and_paste_keep_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, DOC);
    let [_, poll, _, after] = ids(&view, cx);
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.find("lunch", cx)));
    let found =
        view.read_with(cx, |view, cx| view.state().read(cx).found().map(|f| f.matches().len()));
    assert_eq!(found, Some(0));
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.end_find(cx)));

    press_row(&view, poll, cx);
    let copied = view.read_with(cx, |view, cx| view.state().read(cx).copy()).expect("copied");
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.select(Selection::caret(after, "after".len()), cx);
            state.paste(&copied, cx);
        })
    });
    settle(cx);
    let doc = view.read_with(cx, |view, cx| view.state().read(cx).snapshot());
    let polls: Vec<_> =
        doc.flat().into_iter().filter(|id| doc.get(*id).unwrap().kind.is("acme.poll")).collect();
    assert_eq!(polls.len(), 2, "pasted as a block");
    let (old, new) = (doc.get(polls[0]).unwrap(), doc.get(polls[1]).unwrap());
    assert_ne!(old.id, new.id);
    assert_eq!((&old.props, &old.content), (&new.props, &new.content));
    assert_eq!(doc.children(Some(new.id)).len(), 1, "with what is nested in it");
    assert_eq!(text(&view, after, cx), "after");
}
