// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Collapsed toggles kept by an app: read, heard of and put back.

use std::cell::RefCell;
use std::rc::Rc;

use editor_model::{BlockId, Selection, kinds};
use ui::TestAppContext;

use super::*;

/// "Details" made a toggle holding "hidden", with "after" below it.
fn toggle_with_child(cx: &mut TestAppContext) -> (Editor, [BlockId; 3]) {
    cx.update(crate::init);
    let editor =
        cx.update(|cx| Editor::from_markdown("Details\n\nhidden\n\nafter\n", Options::new(1), cx));
    let ids: Vec<BlockId> = cx.read(|cx| editor.document(cx).flat());
    cx.update(|cx| {
        let state = editor.state(cx);
        state.update(cx, |state, cx| {
            state.select(Selection::caret(ids[0], 0), cx);
            assert!(state.turn_into(kinds::TOGGLE, None, cx));
            state.select(Selection::caret(ids[1], 0), cx);
            state.indent(cx);
        });
    });
    let doc = cx.read(|cx| editor.document(cx));
    assert_eq!(doc.parent(ids[1]), Some(ids[0]), "nested under the toggle");
    (editor, [ids[0], ids[1], ids[2]])
}

fn folds(editor: &Editor, cx: &mut TestAppContext) -> (Rc<RefCell<usize>>, ui::Subscription) {
    let heard: Rc<RefCell<usize>> = Rc::default();
    let count = heard.clone();
    let subscription = cx.update(|cx| {
        editor.subscribe(cx, move |_, change, _| {
            if *change == Change::Folded {
                *count.borrow_mut() += 1;
            }
        })
    });
    (heard, subscription)
}

#[ui::test]
fn collapsed_toggles_are_read_heard_of_and_put_back(cx: &mut TestAppContext) {
    let (editor, [toggle, child, after]) = toggle_with_child(cx);
    let (heard, _listening) = folds(&editor, cx);
    assert!(cx.read(|cx| editor.collapsed_toggles(cx)).is_empty(), "toggles start open");

    // Not a toggle, or gone: passed over, and nothing changes.
    cx.update(|cx| editor.set_collapsed_toggles([child, after, BlockId(u128::MAX)], cx));
    cx.run_until_parked();
    assert_eq!(*heard.borrow(), 0);

    cx.update(|cx| editor.set_collapsed_toggles([toggle], cx));
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| editor.collapsed_toggles(cx)), vec![toggle]);
    assert_eq!(*heard.borrow(), 1, "one change heard");
    assert!(
        cx.read(|cx| editor.selection(cx)).head().is_some_and(|at| at.block == toggle),
        "the caret leaves the hidden child"
    );
    let saved = cx.read(|cx| editor.save(cx)).expect("saves");

    // Folding is not part of the document: another editor opens it open,
    // and the app puts it back.
    let reopened = cx.update(|cx| Editor::open(&saved, Options::new(2), cx)).expect("opens");
    assert!(cx.read(|cx| reopened.collapsed_toggles(cx)).is_empty());
    cx.update(|cx| reopened.set_collapsed_toggles([toggle], cx));
    assert_eq!(cx.read(|cx| reopened.collapsed_toggles(cx)), vec![toggle]);

    // Selecting inside opens it, which is heard of too.
    cx.update(|cx| editor.select(Selection::caret(child, 0), cx));
    cx.run_until_parked();
    assert!(cx.read(|cx| editor.collapsed_toggles(cx)).is_empty());
    assert_eq!(*heard.borrow(), 2);

    // Loading another document starts open and tells nothing.
    cx.update(|cx| editor.set_collapsed_toggles([toggle], cx));
    cx.run_until_parked();
    assert_eq!(*heard.borrow(), 3);
    cx.update(|cx| editor.load(&saved, 3, cx)).expect("loads");
    cx.run_until_parked();
    assert!(cx.read(|cx| editor.collapsed_toggles(cx)).is_empty());
    assert_eq!(*heard.borrow(), 3);
}

#[ui::test]
fn a_toggle_turned_into_another_kind_is_heard_opening(cx: &mut TestAppContext) {
    let (editor, [toggle, ..]) = toggle_with_child(cx);
    cx.update(|cx| editor.set_collapsed_toggles([toggle], cx));
    cx.run_until_parked();
    let (heard, _listening) = folds(&editor, cx);
    cx.update(|cx| {
        let state = editor.state(cx);
        state.update(cx, |state, cx| {
            state.select(Selection::caret(toggle, 0), cx);
            assert!(state.turn_into(kinds::PARAGRAPH, None, cx));
        });
    });
    cx.run_until_parked();
    assert!(cx.read(|cx| editor.collapsed_toggles(cx)).is_empty());
    assert_eq!(*heard.borrow(), 1);
}
