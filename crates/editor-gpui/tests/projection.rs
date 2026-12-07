// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Frames keep the rows and each block's node from earlier frames, and
//! redo only what a change touched.

extern crate ui as gpui;

mod common;

use common::{blocks, open, settle};
use editor_commands::DropPlace;
use editor_gpui::{EditorState, EditorView, ProjectionCounts};
use editor_model::{BlockId, Intent, Op, Selection, Transaction, kinds};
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

/// The rows the last frame listed are the ones the state says are
/// drawn.
fn assert_rows(view: &Entity<EditorView>, cx: &mut VisualTestContext, step: &str) {
    let (listed, visible) = view.read_with(cx, |view, cx| {
        let state = view.state().read(cx);
        (view.listed_rows(), state.visible_order(&state.snapshot()))
    });
    assert_eq!(listed, visible, "rows after {step}");
}

/// Picks `id` up by its handle and lets it go at `place`.
fn drag(s: &mut EditorState, id: BlockId, place: DropPlace, cx: &mut ui::Context<EditorState>) {
    s.press_handle(id, point(px(0.), px(0.)), cx);
    s.drag_blocks_to(Some(place), cx);
    s.release_handle(cx);
}

/// Three items, each holding `children` nested items.
fn nested(children: usize) -> String {
    let mut markdown = String::new();
    for parent in 0..3 {
        markdown.push_str(&format!("- parent {parent}\n"));
        for child in 0..children {
            markdown.push_str(&format!("  - child {parent}.{child}\n"));
        }
    }
    markdown
}

fn paragraphs(count: usize) -> String {
    (0..count).map(|ix| format!("Paragraph {ix}\n\n")).collect()
}

#[ui::test]
fn typing_projects_only_the_block_typed_in(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &paragraphs(200));
    let ids = blocks(&view, cx);
    edit(&view, cx, |s, cx| s.select(Selection::caret(ids[3], 0), cx));
    let before = counts(&view, cx);
    assert!(before.nodes > 3, "the first frame projects the rows in view");
    for _ in 0..5 {
        edit(&view, cx, |s, cx| s.insert_text("x", cx));
    }
    let after = counts(&view, cx);
    assert_eq!(after.nodes - before.nodes, 5, "one node a keystroke");
    assert_eq!(after.orders, before.orders, "typing keeps the rows");
    assert_rows(&view, cx, "typing");

    // A frame with nothing changed projects nothing.
    view.update(cx, |_, cx| cx.notify());
    settle(cx);
    assert_eq!(counts(&view, cx), after);
}

#[ui::test]
fn a_new_block_lists_again_only_its_parent(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &nested(40));
    let doc = view.read_with(cx, |view, cx| view.state().read(cx).snapshot());
    let parents: Vec<BlockId> = doc.root().to_vec();
    assert_eq!(parents.len(), 3);
    let child = doc.children(Some(parents[1]))[5];
    let end = doc.get(child).map_or(0, |block| block.content.len());
    edit(&view, cx, |s, cx| s.select(Selection::caret(child, end), cx));
    let before = counts(&view, cx);
    edit(&view, cx, |s, cx| s.newline(cx));
    let after = counts(&view, cx);
    assert_eq!(after.orders - before.orders, 1, "a new block lists the rows again");
    assert_eq!(after.subtrees - before.subtrees, 1, "only under the parent that changed");
    assert_rows(&view, cx, "a new block");
}

/// A fixed-seed sequence of edits, collapses, undos and changes from
/// outside the state: after each, the rows are what the state says.
#[ui::test]
fn rows_follow_every_kind_of_change(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &paragraphs(30));
    let mut seed: u64 = 0x2545_F491_4F6C_DD1D;
    let mut next = |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % below as u64) as usize
    };
    for step in 0..120 {
        let ids = blocks(&view, cx);
        let id = ids[next(ids.len())];
        let choice = next(10);
        let other = ids[next(ids.len())];
        let place = match next(3) {
            0 => DropPlace::Before(other),
            1 => DropPlace::After(other),
            _ => DropPlace::Into(other),
        };
        edit(&view, cx, |s, cx| s.select(Selection::caret(id, 0), cx));
        edit(&view, cx, |s, cx| match choice {
            0 => s.insert_text("y", cx),
            1 => s.newline(cx),
            2 => s.backspace(false, cx),
            3 => s.indent(cx),
            4 => s.outdent(cx),
            5 => s.undo(cx),
            6 => s.redo(cx),
            9 => drag(s, id, place, cx),
            7 => {
                let collapsed = s.is_collapsed(id);
                s.set_collapsed(id, !collapsed, cx);
            }
            _ => {
                let doc = s.snapshot();
                let kind = match doc.get(id).is_some_and(|b| b.kind.is(kinds::TOGGLE)) {
                    true => kinds::PARAGRAPH,
                    false => kinds::TOGGLE,
                };
                let tx = Transaction::new(Intent::Command)
                    .op(Op::SetKind { id, kind: editor_model::BlockKind::new(kind) });
                let _ = s.store_mut().apply(&tx, None);
                s.refresh(cx);
            }
        });
        assert_rows(&view, cx, &format!("step {step} ({choice})"));
    }
}

#[ui::test]
fn a_block_dragged_to_another_parent_lists_the_rows_again(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &nested(4));
    let doc = view.read_with(cx, |view, cx| view.state().read(cx).snapshot());
    let parents: Vec<BlockId> = doc.root().to_vec();
    let child = doc.children(Some(parents[0]))[1];
    let before = counts(&view, cx);
    edit(&view, cx, |s, cx| drag(s, child, DropPlace::Into(parents[2]), cx));
    let after = counts(&view, cx);
    assert_eq!(after.orders - before.orders, 1, "a move lists the rows again");
    assert_eq!(after.subtrees - before.subtrees, 2, "under the two parents it moved between");
    assert_rows(&view, cx, "a move into another parent");
    let rows = view.read_with(cx, |view, _| view.listed_rows());
    let at = |id| rows.iter().position(|row| *row == id).unwrap();
    assert_eq!(at(child), at(parents[2]) + 1, "it is drawn as the first child");

    // Back out to the top level, after the last parent's children.
    let last = *doc.children(Some(parents[2])).last().unwrap();
    edit(&view, cx, |s, cx| drag(s, child, DropPlace::After(parents[2]), cx));
    assert_rows(&view, cx, "a move to the top level");
    let rows = view.read_with(cx, |view, _| view.listed_rows());
    assert_eq!(rows.last(), Some(&child));
    assert!(rows.contains(&last));

    // Undo puts it back, and the rows follow.
    edit(&view, cx, |s, cx| s.undo(cx));
    edit(&view, cx, |s, cx| s.undo(cx));
    assert_rows(&view, cx, "undoing both moves");
    let doc = view.read_with(cx, |view, cx| view.state().read(cx).snapshot());
    assert_eq!(doc.parent(child), Some(parents[0]));
}

#[ui::test]
fn a_store_swapped_in_from_outside_is_projected_again(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &paragraphs(20));
    let ids = blocks(&view, cx);
    let before = counts(&view, cx);
    // Another store of the same document, under the same registry,
    // edited further than this one: its revisions are no guide to
    // what this view kept.
    edit(&view, cx, |s, cx| {
        let doc = s.snapshot();
        // Made as the state's own was, so no full read tells them apart.
        let mut other = Store::new(doc.registry().clone(), 9);
        let ops = Transaction { ops: doc.insert_ops(), selection: None, intent: Intent::Command };
        other.apply_unrecorded(&ops).unwrap();
        assert_eq!(other.full_reads(), s.store_mut().full_reads());
        for _ in 0..4 {
            let edit = Op::ReplaceText {
                id: ids[0],
                range: 0..0,
                with: editor_model::InlineText::plain("z"),
            };
            other.apply(&Transaction::new(Intent::Command).op(edit), None).unwrap();
        }
        *s.store_mut() = other;
        s.refresh(cx);
    });
    let after = counts(&view, cx);
    assert_eq!(after.orders - before.orders, 1);
    assert!(after.nodes - before.nodes >= ids.len(), "the rows in view are projected again");
    assert_rows(&view, cx, "swapping the store");
    let text = view.read_with(cx, |view, cx| view.state().read(cx).markdown());
    assert!(text.starts_with("zzzzParagraph 0"));
}
