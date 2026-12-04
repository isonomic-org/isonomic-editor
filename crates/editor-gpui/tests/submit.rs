// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The submit policy of a compact editor: Enter submits, Shift-Enter
//! splits the block.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{blocks, keys, markdown, open, type_text};
use editor_gpui::{EditorEvent, Preset, SubmitPolicy};
use ui::TestAppContext;

#[ui::test]
fn enter_submits_and_shift_enter_splits(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "hello\n");
    let state = view.read_with(cx, |view, _| view.state().clone());
    let heard: Rc<RefCell<Vec<EditorEvent>>> = Rc::default();
    let log = heard.clone();
    let _subscription = cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &EditorEvent, _| log.borrow_mut().push(event.clone()))
    });
    let submitted = || heard.borrow().iter().filter(|e| **e == EditorEvent::Submitted).count();

    // A document splits on Enter and submits nothing.
    keys(cx, "end enter");
    assert_eq!(blocks(&view, cx).len(), 2);
    assert_eq!(submitted(), 0);
    keys(cx, "secondary-z");

    state.update(cx, |state, _| state.set_submit_policy(SubmitPolicy::Submit));
    assert_eq!(state.read_with(cx, |state, _| state.submit_policy()), SubmitPolicy::Submit);
    let before = markdown(&view, cx);
    keys(cx, "end enter");
    assert_eq!(submitted(), 1);
    assert_eq!(markdown(&view, cx), before, "submitting changes nothing");

    keys(cx, "shift-enter");
    type_text(cx, "world");
    assert_eq!(markdown(&view, cx), "hello\n\nworld\n");
    assert_eq!(submitted(), 1);

    // With the insert menu open, Enter chooses, as anywhere.
    keys(cx, "enter");
    assert_eq!(submitted(), 2);
    type_text(cx, " /quote");
    keys(cx, "enter");
    assert_eq!(submitted(), 2, "the menu took Enter");
    assert_eq!(markdown(&view, cx), "hello\n\n> world\n");
}

#[ui::test]
fn enter_adds_a_line_in_code_and_does_nothing_when_read_only(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "hello\n\n```\nfn a()\n```\n");
    let state = view.read_with(cx, |view, _| view.state().clone());
    let heard: Rc<RefCell<Vec<EditorEvent>>> = Rc::default();
    let log = heard.clone();
    let _subscription = cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &EditorEvent, _| log.borrow_mut().push(event.clone()))
    });
    let submitted = || heard.borrow().iter().filter(|e| **e == EditorEvent::Submitted).count();
    state.update(cx, |state, _| state.set_submit_policy(SubmitPolicy::Submit));

    // In code, Enter is a line of the code, not a submission.
    keys(cx, "down end enter");
    type_text(cx, "{}");
    assert_eq!(markdown(&view, cx), "hello\n\n```\nfn a()\n{}\n```\n");
    assert_eq!(submitted(), 0);

    // Read-only: Enter neither submits nor splits, in text or in code.
    // The preset sets Newline; a host may still ask for Submit.
    state.update(cx, |state, cx| state.set_preset(Preset::ReadOnly, cx));
    state.update(cx, |state, _| state.set_submit_policy(SubmitPolicy::Submit));
    let before = markdown(&view, cx);
    keys(cx, "enter shift-enter document-start enter shift-enter");
    assert_eq!(submitted(), 0);
    assert_eq!(markdown(&view, cx), before);
}
