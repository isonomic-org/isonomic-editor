// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A callout's icon opens a list of icons, and choosing one is one undo
//! step; a callout's children are drawn inside its background.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, open, settle};
use editor_gpui::{CALLOUT_ICONS, EditorView, Preset, callout_icon};
use editor_model::{BlockId, kinds};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

fn turn_into_callout(view: &Entity<EditorView>, cx: &mut VisualTestContext) {
    view.update(cx, |view, cx| {
        view.state().update(cx, |s, cx| s.turn_into(kinds::CALLOUT, None, cx))
    });
    settle(cx);
}

fn icon(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |view, cx| {
        callout_icon(view.state().read(cx).snapshot().get(id).unwrap()).to_owned()
    })
}

fn picker(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Option<BlockId> {
    view.read_with(cx, |view, cx| view.state().read(cx).icon_picker())
}

fn press_icon(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) {
    let at = view.read_with(cx, |view, _| view.icon_button_bounds(id));
    cx.simulate_click(at.expect("the icon is drawn").center(), Modifiers::none());
    settle(cx);
}

#[ui::test]
fn the_icon_opens_a_list_and_a_choice_is_one_step(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "note\n");
    let id = blocks(&view, cx)[0];
    turn_into_callout(&view, cx);
    assert_eq!(icon(&view, id, cx), CALLOUT_ICONS[0], "a new callout has the first icon");

    press_icon(&view, id, cx);
    assert_eq!(picker(&view, cx), Some(id));
    let choice = view.read_with(cx, |view, _| view.icon_choice_bounds(2));
    cx.simulate_click(choice.expect("the list is drawn").center(), Modifiers::none());
    settle(cx);
    assert_eq!(picker(&view, cx), None, "choosing closes the list");
    assert_eq!(icon(&view, id, cx), CALLOUT_ICONS[2]);

    keys(cx, "secondary-z");
    assert_eq!(icon(&view, id, cx), CALLOUT_ICONS[0], "one undo step");

    // A second press, or Escape, closes it and changes nothing.
    press_icon(&view, id, cx);
    press_icon(&view, id, cx);
    assert_eq!(picker(&view, cx), None);
    press_icon(&view, id, cx);
    keys(cx, "escape");
    assert_eq!(picker(&view, cx), None);
    assert_eq!(icon(&view, id, cx), CALLOUT_ICONS[0]);
}

#[ui::test]
fn a_read_only_callout_opens_no_list(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "note\n");
    let id = blocks(&view, cx)[0];
    turn_into_callout(&view, cx);
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.set_preset(Preset::ReadOnly, cx)));
    settle(cx);
    assert_eq!(view.read_with(cx, |view, _| view.icon_button_bounds(id)), None, "nothing to press");
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.toggle_icon_picker(id, cx)));
    assert_eq!(picker(&view, cx), None);
}

#[ui::test]
fn children_are_drawn_inside_the_callout(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "note\n\ninside\n\nafter\n");
    let ids = blocks(&view, cx);
    turn_into_callout(&view, cx);
    keys(cx, "down tab");
    let doc = view.read_with(cx, |view, cx| view.state().read(cx).snapshot());
    assert_eq!(doc.parent(ids[1]), Some(ids[0]), "nested under the callout");
    let marks = |id| view.read_with(cx, |view, _| view.frame_marks(id));
    assert_eq!(marks(ids[1]), 1, "the child is drawn on the callout's background");
    assert_eq!(marks(ids[2]), 0, "the block after it is not");
    let bounds = |id| view.read_with(cx, |view, _| view.leaf_bounds(id)).expect("drawn");
    assert!(bounds(ids[1]).left() > bounds(ids[2]).left(), "inside, so further in");
}
