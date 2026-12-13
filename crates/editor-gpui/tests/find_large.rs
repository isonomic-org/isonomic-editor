// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding in large documents: an edit searches only the blocks it
//! changed, and a new query leaves most of a large document to the
//! background.

extern crate ui as gpui;

mod common;

use common::open;
use editor_gpui::{EditorState, EditorView};
use editor_model::Selection;
use ui::{Context, Entity, VisualTestContext};

/// `count` paragraphs, each holding "fox" once.
fn foxes(count: usize) -> String {
    (0..count).map(|at| format!("Paragraph {at} has a fox.\n\n")).collect()
}

fn state<R>(
    view: &Entity<EditorView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut EditorState, &mut Context<EditorState>) -> R,
) -> R {
    view.update(cx, |view, cx| view.state().update(cx, f))
}

/// The current match's place, how many matches there are, whether the
/// search is complete and how many blocks it has searched.
fn found(
    view: &Entity<EditorView>,
    cx: &mut VisualTestContext,
) -> (Option<usize>, usize, bool, usize) {
    view.read_with(cx, |view, cx| {
        let find = view.state().read(cx).found().expect("the search is open");
        (find.current(), find.matches().len(), find.complete(), find.blocks_searched())
    })
}

#[ui::test]
fn an_edit_searches_only_the_block_it_changed(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, &foxes(500));
    state(&view, cx, |state, cx| state.find("fox", cx));
    let (current, count, complete, searched) = found(&view, cx);
    assert_eq!((current, count, complete), (Some(0), 500, true));
    assert_eq!(searched, 500, "a small document is searched at once, every block once");

    // Typing into one block searches that block only.
    let third = state(&view, cx, |state, _| state.snapshot().flat()[2]);
    state(&view, cx, |state, cx| {
        state.select(Selection::caret(third, 0), cx);
        state.insert_text("fox ", cx);
    });
    let (_, count, _, after) = found(&view, cx);
    assert_eq!(count, 501);
    assert_eq!(after, searched + 1);

    // Stepping searches nothing again.
    state(&view, cx, |state, cx| state.find_next(true, cx));
    assert_eq!(found(&view, cx).3, after);

    // Undo searches the block it changed back, and removing blocks
    // searches none.
    state(&view, cx, |state, cx| state.undo(cx));
    let (_, count, _, undone) = found(&view, cx);
    assert_eq!((count, undone), (500, after + 1));
    let doomed = state(&view, cx, |state, _| state.snapshot().flat()[10..20].to_vec());
    state(&view, cx, |state, cx| {
        state.select(Selection::Blocks(doomed), cx);
        state.backspace(false, cx);
    });
    let (_, count, _, removed) = found(&view, cx);
    assert_eq!(count, 490);
    assert!(removed <= undone + 1, "at most the block the selection settles in");

    // A new query searches everything again.
    state(&view, cx, |state, cx| state.find("paragraph", cx));
    let (_, count, _, again) = found(&view, cx);
    assert_eq!(count, 490);
    assert_eq!(again, removed + 490);
}

#[ui::test]
fn a_large_document_is_searched_in_the_background(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, &foxes(3_000));
    let first = state(&view, cx, |state, _| state.snapshot().flat()[1_000]);
    state(&view, cx, |state, cx| {
        state.select(Selection::caret(first, 0), cx);
        state.find("fox", cx);
    });
    // Only the blocks from the selection's on are searched yet; the
    // first match after the selection is selected at once.
    let (current, count, complete, searched) = found(&view, cx);
    assert!(!complete);
    assert_eq!(searched, editor_gpui::FIND_NEAR);
    assert_eq!((current, count), (Some(0), editor_gpui::FIND_NEAR));
    let selected = state(&view, cx, |state, _| state.selection().clone());
    assert_eq!(selected.head().map(|at| at.block), Some(first));

    // An edit while the rest is searched: in a block searched already
    // and in one not searched yet.
    let (near, far) = state(&view, cx, |state, _| {
        let flat = state.snapshot().flat();
        (flat[1_001], flat[5])
    });
    state(&view, cx, |state, cx| {
        state.select(Selection::caret(near, 0), cx);
        state.insert_text("fox ", cx);
        state.select(Selection::caret(far, 0), cx);
        state.insert_text("fox ", cx);
    });
    let (_, count, complete, _) = found(&view, cx);
    assert!(!complete);
    assert_eq!(count, editor_gpui::FIND_NEAR + 1, "the block searched already is searched again");

    // The answer comes: every match, the edits made meanwhile included.
    cx.run_until_parked();
    let (_, count, complete, searched) = found(&view, cx);
    assert!(complete);
    assert_eq!(count, 3_002);
    assert!(searched < 3_000 + 10, "each block searched about once, not {searched}");
    let doc = state(&view, cx, |state, _| state.snapshot());
    assert_eq!(
        view.read_with(cx, |view, cx| view.state().read(cx).found().unwrap().matches().to_vec()),
        editor_commands::find_all(&doc, "fox"),
        "the same as a search of the whole document"
    );
}

#[ui::test]
fn a_newer_query_drops_the_older_answer(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, &foxes(3_000));
    state(&view, cx, |state, cx| state.find("f", cx));
    state(&view, cx, |state, cx| state.find("fo", cx));
    cx.run_until_parked();
    let doc = state(&view, cx, |state, _| state.snapshot());
    let (_, count, complete, _) = found(&view, cx);
    assert!(complete);
    assert_eq!(count, editor_commands::find_all(&doc, "fo").len());
    // Closing the search drops what is still being searched.
    state(&view, cx, |state, cx| {
        state.find("has", cx);
        state.end_find(cx);
    });
    cx.run_until_parked();
    assert!(view.read_with(cx, |view, cx| view.state().read(cx).found().is_none()));
}

#[ui::test]
fn with_no_match_near_the_answer_selects_the_first_after_the_selection(
    cx: &mut gpui::TestAppContext,
) {
    let mut text = foxes(3_000);
    text.push_str("The last one holds a needle.\n");
    let (view, cx) = open(cx, &text);
    state(&view, cx, |state, cx| state.find("needle", cx));
    let (current, count, complete, _) = found(&view, cx);
    assert_eq!((current, count, complete), (None, 0, false));
    cx.run_until_parked();
    let (current, count, complete, _) = found(&view, cx);
    assert_eq!((current, count, complete), (Some(0), 1, true));
    let last = state(&view, cx, |state, _| *state.snapshot().flat().last().unwrap());
    let head = state(&view, cx, |state, _| state.selection().head().map(|at| at.block));
    assert_eq!(head, Some(last));
}
