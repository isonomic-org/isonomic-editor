// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What frames keep across changes from outside the state: a store
//! swapped in whole, changes merged from another replica, and blocks
//! moved by their handles.

extern crate ui as gpui;

mod common;

use common::{blocks, open, settle};
use editor_commands::DropPlace;
use editor_gpui::{EditorState, EditorView, ProjectionCounts};
use editor_model::{BlockId, InlineText, Intent, Op, Selection, Transaction};
use editor_store::Store;
use ui::{Entity, TestAppContext, VisualTestContext, point, px};

fn counts(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> ProjectionCounts {
    view.read_with(cx, |view, _| view.projection_counts())
}

fn edit(
    view: &Entity<EditorView>,
    cx: &mut VisualTestContext,
    act: impl FnOnce(&mut EditorState, &mut ui::Context<EditorState>),
) {
    view.update(cx, |view, cx| view.state().update(cx, act));
    settle(cx);
}

fn assert_rows(view: &Entity<EditorView>, cx: &mut VisualTestContext, step: &str) {
    let (listed, visible) = view.read_with(cx, |view, cx| {
        let state = view.state().read(cx);
        (view.listed_rows(), state.visible_order(&state.snapshot()))
    });
    assert_eq!(listed, visible, "rows after {step}");
}

fn paragraphs(word: &str, count: usize) -> String {
    (0..count).map(|ix| format!("{word} {ix}\n\n")).collect()
}

fn replace(id: BlockId, range: std::ops::Range<usize>, with: &str) -> Transaction {
    Transaction::new(Intent::Command).op(Op::ReplaceText {
        id,
        range,
        with: InlineText::plain(with),
    })
}

/// The store a view's state holds, read through a closure.
fn with_store<R>(
    view: &Entity<EditorView>,
    cx: &mut VisualTestContext,
    read: impl FnOnce(&mut Store) -> R,
) -> R {
    view.update(cx, |view, cx| view.state().update(cx, |s, _| read(s.store_mut())))
}

#[ui::test]
fn a_swapped_store_with_the_same_registry_is_projected_anew(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &paragraphs("Paragraph", 6));
    let ids = blocks(&view, cx);
    let (registry, revision) = view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        (doc.registry().clone(), doc.revision())
    });

    // The same registry and replica, so the same block ids under the
    // same revisions, and one change more so its revision is higher.
    let mut other = Store::new(registry.clone(), 1);
    let doc = editor_formats::from_markdown(&paragraphs("Other", 6), registry, other.ids());
    let tx = Transaction { ops: doc.insert_ops(), selection: None, intent: Intent::Command };
    other.apply_unrecorded(&tx).expect("the blocks insert");
    assert_eq!(other.snapshot().flat(), ids, "the same block ids");
    other.apply_unrecorded(&replace(ids[5], 0..0, "Last ")).expect("the text changes");
    assert!(other.snapshot().revision() > revision);
    assert_eq!(other.full_reads(), 0, "no full read tells the stores apart");

    let before = counts(&view, cx);
    edit(&view, cx, |s, cx| {
        *s.store_mut() = other;
        s.refresh(cx);
    });
    let after = counts(&view, cx);
    assert_eq!(after.nodes - before.nodes, ids.len(), "every node is made again");
    assert_eq!(after.orders - before.orders, 1, "the rows are listed again");
    assert_rows(&view, cx, "a swap");
    let markdown = common::markdown(&view, cx);
    assert!(markdown.starts_with("Other 0") && !markdown.contains("Paragraph"), "{markdown}");
}

/// Another replica of the view's document, and a way to send what it
/// changed to the view.
fn replica(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Store {
    let registry =
        view.read_with(cx, |view, cx| view.state().read(cx).snapshot().registry().clone());
    let bytes = with_store(view, cx, |store| store.export_snapshot()).expect("it exports");
    Store::open(registry, 2, &bytes).expect("it opens")
}

fn sync(view: &Entity<EditorView>, cx: &mut VisualTestContext, from: &Store) {
    let version = with_store(view, cx, |store| store.version());
    let bytes = from.export_since(&version).expect("it exports");
    edit(view, cx, |s, cx| {
        s.store_mut().import(&bytes).expect("it imports");
        s.refresh(cx);
    });
}

#[ui::test]
fn a_remote_keystroke_projects_only_its_block(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &paragraphs("Paragraph", 40));
    let ids = blocks(&view, cx);
    let mut remote = replica(&view, cx);
    edit(&view, cx, |s, cx| s.select(Selection::caret(ids[2], 0), cx));
    let (generation, reads) =
        with_store(&view, cx, |store| (store.generation(), store.full_reads()));
    let before = counts(&view, cx);

    // A letter, an emoji joined from several scalars, and CJK text.
    let mut at = 0;
    for typed in ["x", "👩‍👩‍👧", "漢字"] {
        remote.apply(&replace(ids[3], at..at, typed), None).expect("it types");
        at += typed.len();
        sync(&view, cx, &remote);
    }
    let after = counts(&view, cx);
    assert_eq!(after.nodes - before.nodes, 3, "one node a remote keystroke");
    assert_eq!(after.subtrees, before.subtrees, "no children listed again");
    assert_eq!(
        with_store(&view, cx, |store| (store.generation(), store.full_reads())),
        (generation, reads),
        "a merged keystroke is no full read"
    );
    assert_rows(&view, cx, "remote keystrokes");
    let text = view.read_with(cx, |view, cx| {
        view.state().read(cx).snapshot().get(ids[3]).map(|b| b.content.text().to_owned())
    });
    assert_eq!(text.as_deref(), Some("x👩‍👩‍👧漢字Paragraph 3"));

    // Typing here after the merge, and undoing it, still touches one
    // block a step; the remote text stays.
    let before = counts(&view, cx);
    edit(&view, cx, |s, cx| s.insert_text("é", cx));
    edit(&view, cx, |s, cx| s.undo(cx));
    let after = counts(&view, cx);
    assert_eq!(after.nodes - before.nodes, 2);
    assert_rows(&view, cx, "a local edit and its undo");
    let markdown = common::markdown(&view, cx);
    assert!(markdown.contains("x👩‍👩‍👧漢字Paragraph 3") && !markdown.contains('é'), "{markdown}");
}

/// Picks `id` up by its handle and lets it go at `place`.
fn drag(s: &mut EditorState, id: BlockId, place: DropPlace, cx: &mut ui::Context<EditorState>) {
    s.press_handle(id, point(px(0.), px(0.)), cx);
    s.drag_blocks_to(Some(place), cx);
    s.release_handle(cx);
}

#[ui::test]
fn blocks_dragged_among_their_siblings_list_the_rows_again(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &paragraphs("Paragraph", 8));
    let ids = blocks(&view, cx);

    // One block, down past two others.
    let before = counts(&view, cx);
    edit(&view, cx, |s, cx| drag(s, ids[1], DropPlace::After(ids[3]), cx));
    let after = counts(&view, cx);
    assert_eq!(after.orders - before.orders, 1, "a move lists the rows again");
    assert_rows(&view, cx, "a move down");
    let rows = view.read_with(cx, |view, _| view.listed_rows());
    assert_eq!(&rows[..5], &[ids[0], ids[2], ids[3], ids[1], ids[4]]);

    // A block selection, up to the top.
    edit(&view, cx, |s, cx| s.select(Selection::Blocks(vec![ids[5], ids[6]]), cx));
    edit(&view, cx, |s, cx| drag(s, ids[5], DropPlace::Before(ids[0]), cx));
    assert_rows(&view, cx, "a block selection moved up");
    let rows = view.read_with(cx, |view, _| view.listed_rows());
    assert_eq!(&rows[..3], &[ids[5], ids[6], ids[0]]);

    // Undo puts both moves back, and the rows follow.
    edit(&view, cx, |s, cx| s.undo(cx));
    edit(&view, cx, |s, cx| s.undo(cx));
    assert_rows(&view, cx, "undoing both moves");
    assert_eq!(view.read_with(cx, |view, _| view.listed_rows()), ids);

    // A move merged from another replica lists them again too.
    let mut remote = replica(&view, cx);
    let tx =
        Transaction::new(Intent::Command).op(Op::MoveBlock { id: ids[7], parent: None, index: 0 });
    remote.apply(&tx, None).expect("it moves");
    sync(&view, cx, &remote);
    assert_rows(&view, cx, "a remote move");
    assert_eq!(view.read_with(cx, |view, _| view.listed_rows())[0], ids[7]);
}
