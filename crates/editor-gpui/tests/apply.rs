// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Changing an editor from outside the view: a command's transaction
//! through `EditorState::apply`, and another replica's updates through
//! `EditorState::merge`.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use common::{blocks, markdown, open};
use editor_gpui::{EditorEvent, EditorState, Preset};
use editor_model::{BlockId, InlineText, Intent, Op, Position, Selection, Transaction};
use ui::{AppContext as _, Entity, Subscription, VisualTestContext};

fn state_of(
    view: &Entity<editor_gpui::EditorView>,
    cx: &mut VisualTestContext,
) -> Entity<EditorState> {
    view.read_with(cx, |view, _| view.state().clone())
}

/// Every event the state sends, from now on.
fn listen(
    state: &Entity<EditorState>,
    cx: &mut VisualTestContext,
) -> (Rc<RefCell<Vec<EditorEvent>>>, Subscription) {
    let heard: Rc<RefCell<Vec<EditorEvent>>> = Rc::default();
    let log = heard.clone();
    let subscription = cx.update(|_, cx| {
        cx.subscribe(state, move |_, event: &EditorEvent, _| log.borrow_mut().push(event.clone()))
    });
    (heard, subscription)
}

fn replace(id: BlockId, range: Range<usize>, with: &str) -> Op {
    Op::ReplaceText { id, range, with: InlineText::plain(with) }
}

fn apply(state: &Entity<EditorState>, tx: Transaction, cx: &mut VisualTestContext) -> bool {
    state.update(cx, |state, cx| state.apply(tx, cx))
}

fn select(state: &Entity<EditorState>, selection: Selection, cx: &mut VisualTestContext) {
    state.update(cx, |state, cx| state.select(selection, cx));
}

fn selection(state: &Entity<EditorState>, cx: &mut VisualTestContext) -> Selection {
    state.read_with(cx, |state, _| state.selection().clone())
}

fn text(id: BlockId, anchor: usize, head: usize) -> Selection {
    Selection::Text { anchor: Position::new(id, anchor), head: Position::new(id, head) }
}

#[ui::test]
fn a_read_only_editor_refuses_a_transaction(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, "hello\n");
    let state = state_of(&view, cx);
    let first = blocks(&view, cx)[0];
    state.update(cx, |state, cx| state.set_preset(Preset::ReadOnly, cx));
    let (heard, _subscription) = listen(&state, cx);

    let tx = Transaction::new(Intent::Command).op(replace(first, 0..0, "oh, "));
    assert!(!apply(&state, tx, cx), "refused");
    assert_eq!(markdown(&view, cx), "hello\n");
    assert!(!state.read_with(cx, |state, _| state.can_undo()));
    assert!(heard.borrow().is_empty(), "nothing changed, so nothing is sent");

    // Back to editing, the same transaction goes in.
    state.update(cx, |state, cx| state.set_preset(Preset::Document, cx));
    let tx = Transaction::new(Intent::Command).op(replace(first, 0..0, "oh, "));
    assert!(apply(&state, tx, cx));
    assert_eq!(markdown(&view, cx), "oh, hello\n");
    assert_eq!(heard.borrow().last(), Some(&EditorEvent::Edited));
}

#[ui::test]
fn a_transaction_the_store_refuses_changes_nothing(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, "hello\n");
    let state = state_of(&view, cx);
    let first = blocks(&view, cx)[0];
    let (heard, _subscription) = listen(&state, cx);
    // The first operation is fine, the second points past the text:
    // neither goes in.
    let tx = Transaction::new(Intent::Command).op(replace(first, 0..0, "a")).op(replace(
        first,
        40..41,
        "b",
    ));
    assert!(!apply(&state, tx, cx));
    assert_eq!(markdown(&view, cx), "hello\n");
    assert!(!state.read_with(cx, |state, _| state.can_undo()));
    assert!(heard.borrow().is_empty());
}

#[ui::test]
fn a_transaction_is_one_undo_step(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, "one\n\ntwo\n");
    let state = state_of(&view, cx);
    let ids = blocks(&view, cx);
    let tx = Transaction::new(Intent::Command)
        .op(replace(ids[0], 0..3, "ONE"))
        .op(replace(ids[1], 3..3, "!"))
        .op(replace(ids[1], 0..0, "> "));
    assert!(apply(&state, tx, cx));
    assert_eq!(markdown(&view, cx), "ONE\n\n\\> two!\n");
    assert!(state.read_with(cx, |state, _| state.can_undo()));

    // Typing after it is a step of its own.
    state.update(cx, |state, cx| {
        state.select(Selection::caret(ids[0], 3), cx);
        state.insert_text("?", cx);
    });
    assert_eq!(markdown(&view, cx), "ONE?\n\n\\> two!\n");

    state.update(cx, |state, cx| state.undo(cx));
    assert_eq!(markdown(&view, cx), "ONE\n\n\\> two!\n");
    state.update(cx, |state, cx| state.undo(cx));
    assert_eq!(markdown(&view, cx), "one\n\ntwo\n", "one undo takes back every operation");
    assert!(!state.read_with(cx, |state, _| state.can_undo()));
    assert!(state.read_with(cx, |state, _| state.can_redo()));

    state.update(cx, |state, cx| state.redo(cx));
    assert_eq!(markdown(&view, cx), "ONE\n\n\\> two!\n", "and one redo puts them back");
    assert!(state.read_with(cx, |state, _| state.can_redo()));
    state.update(cx, |state, cx| state.redo(cx));
    assert!(!state.read_with(cx, |state, _| state.can_redo()));
}

#[ui::test]
fn the_selection_goes_where_the_transaction_says(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, "hello\n\nworld\n");
    let state = state_of(&view, cx);
    let ids = blocks(&view, cx);
    select(&state, Selection::caret(ids[0], 2), cx);
    let mut tx = Transaction::new(Intent::Command).op(replace(ids[1], 0..0, "big "));
    tx.selection = Some(Selection::caret(ids[1], 4));
    assert!(apply(&state, tx, cx));
    assert_eq!(selection(&state, cx), Selection::caret(ids[1], 4));
}

#[ui::test]
fn a_text_selection_follows_its_text(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, "hello world\n\nsecond\n");
    let state = state_of(&view, cx);
    let ids = blocks(&view, cx);
    let (first, second) = (ids[0], ids[1]);

    // Text put in before the selection moves both ends on.
    select(&state, text(first, 6, 11), cx);
    assert!(apply(&state, Transaction::new(Intent::Command).op(replace(first, 0..0, "oh, ")), cx));
    assert_eq!(markdown(&view, cx), "oh, hello world\n\nsecond\n");
    assert_eq!(selection(&state, cx), text(first, 10, 15), "still on \"world\"");

    // Text put in after it leaves it be.
    select(&state, text(first, 4, 9), cx);
    assert!(apply(&state, Transaction::new(Intent::Command).op(replace(first, 15..15, "!")), cx));
    assert_eq!(selection(&state, cx), text(first, 4, 9));

    // Text put in right at an end goes before that end, as typed text
    // goes before the caret.
    select(&state, text(first, 10, 15), cx);
    assert!(apply(&state, Transaction::new(Intent::Command).op(replace(first, 15..15, "?")), cx));
    assert_eq!(markdown(&view, cx), "oh, hello world?!\n\nsecond\n");
    assert_eq!(selection(&state, cx), text(first, 10, 16));
    assert!(apply(&state, Transaction::new(Intent::Command).op(replace(first, 15..16, "")), cx));
    assert_eq!(selection(&state, cx), text(first, 10, 15));

    // Text in another block leaves it be.
    assert!(apply(&state, Transaction::new(Intent::Command).op(replace(second, 0..0, "a ")), cx));
    assert_eq!(selection(&state, cx), text(first, 10, 15));

    // Text taken out before it pulls it back, counted in bytes.
    select(&state, Selection::caret(first, 15), cx);
    assert!(apply(&state, Transaction::new(Intent::Command).op(replace(first, 0..4, "é")), cx));
    assert_eq!(markdown(&view, cx), "éhello world!\n\na second\n");
    assert_eq!(selection(&state, cx), Selection::caret(first, 13), "still after \"world\"");

    // Text taken out around the caret leaves it where the text was.
    select(&state, Selection::caret(first, 8), cx);
    assert!(apply(&state, Transaction::new(Intent::Command).op(replace(first, 7..13, "")), cx));
    assert_eq!(markdown(&view, cx), "éhello!\n\na second\n");
    assert_eq!(selection(&state, cx), Selection::caret(first, 7));

    // Undo puts back the selection from before the step.
    state.update(cx, |state, cx| state.undo(cx));
    assert_eq!(markdown(&view, cx), "éhello world!\n\na second\n");
    assert_eq!(selection(&state, cx), Selection::caret(first, 8));
}

#[ui::test]
fn a_caret_whose_block_goes_lands_on_text(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, "keep\n\ngone\n");
    let state = state_of(&view, cx);
    let ids = blocks(&view, cx);
    select(&state, Selection::caret(ids[1], 2), cx);
    assert!(apply(
        &state,
        Transaction::new(Intent::Command).op(Op::RemoveBlock { id: ids[1] }),
        cx
    ));
    assert_eq!(markdown(&view, cx), "keep\n");
    let Selection::Text { anchor, head } = selection(&state, cx) else { panic!("a caret") };
    assert_eq!(anchor, head);
    assert_eq!(anchor.block, ids[0]);
}

#[ui::test]
fn a_caret_stays_on_a_grapheme_boundary(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, "ab\n");
    let state = state_of(&view, cx);
    let first = blocks(&view, cx)[0];
    select(&state, Selection::caret(first, 1), cx);
    // A combining acute accent after "a" joins it into one grapheme.
    let tx = Transaction::new(Intent::Command).op(replace(first, 1..1, "\u{301}"));
    assert!(apply(&state, tx, cx));
    let Selection::Text { head, .. } = selection(&state, cx) else { panic!("a caret") };
    let text = "a\u{301}b";
    assert!(editor_model::is_grapheme_boundary(text, head.offset), "offset {}", head.offset);
}

#[ui::test]
fn merging_sends_merged_and_a_refused_merge_sends_nothing(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, "hello\n");
    let state = state_of(&view, cx);
    let bytes = state.read_with(cx, |state, _| state.store().export_snapshot()).expect("saves");
    let registry = std::sync::Arc::new(editor_blocks::standard_registry());
    let store = editor_store::Store::open(registry, 2, &bytes).expect("opens");
    let other = cx.update(|_, cx| cx.new(|_| EditorState::over(store)));
    let (heard, _subscription) = listen(&state, cx);

    let version = state.read_with(cx, |state, _| state.store().version());
    other.update(cx, |other, cx| {
        other.select(Selection::caret(blocks_of(other)[0], 5), cx);
        other.insert_text(" there", cx);
    });
    let updates =
        other.read_with(cx, |other, _| other.store().export_since(&version)).expect("exports");
    let merged = state.update(cx, |state, cx| state.merge(&updates, cx));
    assert!(merged.is_ok());
    assert_eq!(markdown(&view, cx), "hello there\n");
    assert_eq!(*heard.borrow(), vec![EditorEvent::Merged], "not Edited, so nothing echoes back");
    assert!(!state.read_with(cx, |state, _| state.can_undo()), "a merge is no local step");

    // The same updates again change nothing, and still say so.
    state.update(cx, |state, cx| state.merge(&updates, cx)).expect("merges");
    assert_eq!(markdown(&view, cx), "hello there\n");
    assert_eq!(heard.borrow().len(), 2);

    // Bytes that are not updates are refused and send nothing.
    heard.borrow_mut().clear();
    let refused = state.update(cx, |state, cx| state.merge(b"not updates", cx));
    assert!(refused.is_err());
    assert_eq!(markdown(&view, cx), "hello there\n");
    assert!(heard.borrow().is_empty());

    // Merging is allowed in a read-only editor.
    state.update(cx, |state, cx| state.set_preset(Preset::ReadOnly, cx));
    let version = state.read_with(cx, |state, _| state.store().version());
    other.update(cx, |other, cx| other.insert_text("!", cx));
    let updates =
        other.read_with(cx, |other, _| other.store().export_since(&version)).expect("exports");
    state.update(cx, |state, cx| state.merge(&updates, cx)).expect("merges while read-only");
    assert_eq!(markdown(&view, cx), "hello there!\n");
}

fn blocks_of(state: &EditorState) -> Vec<BlockId> {
    state.snapshot().flat()
}

/// A second replica of the state's document, as its own state.
fn replica(state: &Entity<EditorState>, cx: &mut VisualTestContext) -> Entity<EditorState> {
    let bytes = state.read_with(cx, |state, _| state.store().export_snapshot()).expect("saves");
    let registry = std::sync::Arc::new(editor_blocks::standard_registry());
    let store = editor_store::Store::open(registry, 2, &bytes).expect("opens");
    cx.update(|_, cx| cx.new(|_| EditorState::over(store)))
}

/// Types `text` at `offset` of the first block on `other`, then merges
/// that edit into `state`.
fn type_elsewhere(
    state: &Entity<EditorState>,
    other: &Entity<EditorState>,
    offset: usize,
    text: &str,
    cx: &mut VisualTestContext,
) {
    let version = state.read_with(cx, |state, _| state.store().version());
    other.update(cx, |other, cx| {
        other.select(Selection::caret(blocks_of(other)[0], offset), cx);
        other.insert_text(text, cx);
    });
    let updates =
        other.read_with(cx, |other, _| other.store().export_since(&version)).expect("exports");
    state.update(cx, |state, cx| state.merge(&updates, cx)).expect("merges");
}

#[ui::test]
fn a_merge_keeps_the_selection_on_its_text(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, "hello world\n");
    let state = state_of(&view, cx);
    let first = blocks(&view, cx)[0];
    let other = replica(&state, cx);

    // Text put in before the caret moves it on.
    select(&state, Selection::caret(first, 6), cx);
    type_elsewhere(&state, &other, 0, "oh, ", cx);
    assert_eq!(markdown(&view, cx), "oh, hello world\n");
    assert_eq!(selection(&state, cx), Selection::caret(first, 10), "still before \"world\"");

    // Text put in right at the caret goes before it, as with `apply`.
    type_elsewhere(&state, &other, 10, "big ", cx);
    assert_eq!(markdown(&view, cx), "oh, hello big world\n");
    assert_eq!(selection(&state, cx), Selection::caret(first, 14));

    // Text put in after the caret leaves it where it is.
    type_elsewhere(&state, &other, 19, "!", cx);
    assert_eq!(markdown(&view, cx), "oh, hello big world!\n");
    assert_eq!(selection(&state, cx), Selection::caret(first, 14));

    // A range keeps covering its text: "big" here.
    select(&state, text(first, 10, 13), cx);
    type_elsewhere(&state, &other, 4, "well, ", cx);
    assert_eq!(markdown(&view, cx), "oh, well, hello big world!\n");
    assert_eq!(selection(&state, cx), text(first, 16, 19));

    // A caret at the end of the text stays at the end.
    select(&state, Selection::caret(first, 26), cx);
    type_elsewhere(&state, &other, 0, "so ", cx);
    assert_eq!(markdown(&view, cx), "so oh, well, hello big world!\n");
    assert_eq!(selection(&state, cx), Selection::caret(first, 29));
}
