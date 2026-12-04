// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A callout's icon, changed from the button before its text.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, open, settle, type_text};
use editor_gpui::{CALLOUT_ICONS, EditorView, Preset};
use editor_model::{BlockId, PropValue, kinds};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

fn picker(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Option<BlockId> {
    view.read_with(cx, |view, cx| view.state().read(cx).icon_picker())
}

fn icon(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) -> Option<PropValue> {
    view.read_with(cx, |view, cx| {
        view.state().read(cx).snapshot().get(id).and_then(|b| b.props.get("icon").cloned())
    })
}

fn press_icon(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) {
    let button = view.read_with(cx, |view, _| view.icon_button_bounds(id));
    cx.simulate_click(button.expect("the icon is a button").center(), Modifiers::none());
    settle(cx);
}

/// A document with a callout after a paragraph, made from the menu.
fn with_callout(cx: &mut TestAppContext) -> (Entity<EditorView>, &mut VisualTestContext, BlockId) {
    let (view, cx) = open(cx, "x\n");
    keys(cx, "end enter");
    type_text(cx, "/callout");
    keys(cx, "enter");
    type_text(cx, "Note");
    let id = blocks(&view, cx)[1];
    let kind = view.read_with(cx, |view, cx| {
        view.state().read(cx).snapshot().get(id).map(|b| b.kind.as_str().to_owned())
    });
    assert_eq!(kind.as_deref(), Some(kinds::CALLOUT));
    (view, cx, id)
}

#[ui::test]
fn the_icon_opens_a_list_and_one_sets_it(cx: &mut TestAppContext) {
    let (view, cx, id) = with_callout(cx);
    let before = icon(&view, id, cx);
    press_icon(&view, id, cx);
    assert_eq!(picker(&view, cx), Some(id));
    let choice = view.read_with(cx, |view, _| view.icon_choice_bounds(3));
    cx.simulate_click(choice.expect("the list is drawn").center(), Modifiers::none());
    settle(cx);
    assert_eq!(picker(&view, cx), None, "choosing closes the list");
    assert_eq!(icon(&view, id, cx), Some(PropValue::Text(CALLOUT_ICONS[3].into())));

    keys(cx, "secondary-z");
    assert_eq!(icon(&view, id, cx), before, "one undo step");

    // A second press, or Escape, closes it and changes nothing.
    press_icon(&view, id, cx);
    press_icon(&view, id, cx);
    assert_eq!(picker(&view, cx), None);
    press_icon(&view, id, cx);
    keys(cx, "escape");
    assert_eq!(picker(&view, cx), None);
    assert_eq!(icon(&view, id, cx), before);
}

#[ui::test]
fn a_read_only_callout_shows_its_icon_with_nothing_to_press(cx: &mut TestAppContext) {
    let (view, cx, id) = with_callout(cx);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.set_preset(Preset::ReadOnly, cx));
    });
    settle(cx);
    assert!(view.read_with(cx, |view, _| view.icon_button_bounds(id)).is_none());
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.toggle_icon_picker(id, cx)));
    assert_eq!(picker(&view, cx), None);
}
