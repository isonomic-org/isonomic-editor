// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text that reads right to left: rows that start at the right, and the
//! arrow keys, which move the way the text is drawn.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, markdown, open, selection, settle, type_text};
use editor_gpui::EditorView;
use editor_model::{BlockId, Selection};
use ui::{Bounds, Entity, Modifiers, MouseButton, Pixels, TestAppContext, VisualTestContext};
use ui::{point, px};

/// A block's row, where in it its text starts, and its text's bounds.
fn row(
    view: &Entity<EditorView>,
    id: BlockId,
    cx: &mut VisualTestContext,
) -> (Bounds<Pixels>, Pixels, Bounds<Pixels>) {
    view.read_with(cx, |view, _| {
        let (row, start) = view.row_start(id).expect("a row");
        (row, start, view.leaf_bounds(id).expect("text"))
    })
}

fn from_right(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) -> bool {
    let (row, start, text) = row(view, id, cx);
    assert!(row.left() <= text.left() && text.right() <= row.right(), "text inside its row");
    match start > row.center().x {
        true => {
            assert_eq!(text.left(), row.left(), "nothing at the left");
            assert!(text.right() <= start);
            true
        }
        false => {
            assert!(text.left() >= start);
            false
        }
    }
}

fn caret(view: &Entity<EditorView>, cx: &mut VisualTestContext, id: BlockId, offset: usize) {
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.select(Selection::caret(id, offset), cx))
    });
    settle(cx);
}

fn head(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> (BlockId, usize) {
    let head = selection(view, cx).head().expect("a text selection");
    (head.block, head.offset)
}

#[ui::test]
fn a_row_starts_where_its_text_does(cx: &mut TestAppContext) {
    let source = "שלום abc\n\nabc שלום\n\n# כותרת\n\n- פריט\n\n1. פריט\n\n- [ ] פריט\n\n\
                  > ציטוט\n\n```\nשלום\n```\n\nשלום\n\n123\n";
    let (view, cx) = open(cx, source);
    let sides: Vec<bool> =
        blocks(&view, cx).into_iter().map(|id| from_right(&view, id, cx)).collect();
    // Code stays at the left; digits alone follow the text before them.
    assert_eq!(sides, [true, false, true, true, true, true, true, false, true, true]);
}

#[ui::test]
fn the_row_turns_with_its_first_letter_and_nothing_is_stored(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "שלום\n");
    let id = blocks(&view, cx)[0];
    let revision = |cx: &mut VisualTestContext| {
        view.read_with(cx, |view, cx| view.state().read(cx).snapshot().revision())
    };
    let opened = revision(cx);
    settle(cx);
    assert_eq!(revision(cx), opened, "drawing it writes nothing");
    assert!(from_right(&view, id, cx));
    caret(&view, cx, id, 0);
    type_text(cx, "a");
    assert!(!from_right(&view, id, cx));
    assert_eq!(markdown(&view, cx), "aשלום\n");
    keys(cx, "secondary-z");
    assert!(from_right(&view, id, cx));
    assert_eq!(markdown(&view, cx), "שלום\n");
}

#[ui::test]
fn a_new_paragraph_starts_at_the_side_of_the_one_before(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "שלום\n");
    keys(cx, "document-end enter");
    let ids = blocks(&view, cx);
    assert_eq!(ids.len(), 2);
    assert!(from_right(&view, ids[1], cx));
    // Nested blocks step in from the right; each reads its own way.
    let (view, cx) = (view, cx);
    type_text(cx, "- פריט");
    keys(cx, "enter tab");
    type_text(cx, "בן");
    let ids = blocks(&view, cx);
    let (outer, inner) = (row(&view, ids[1], cx), row(&view, ids[2], cx));
    assert!(inner.1 < outer.1, "a level further in from the right");
    assert_eq!(inner.2.left(), outer.2.left());
}

#[ui::test]
fn a_to_do_is_ticked_at_the_right_of_its_text(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "- [ ] פריט\n");
    let id = blocks(&view, cx)[0];
    let (.., text) = row(&view, id, cx);
    let y = text.top() + px(8.);
    cx.simulate_click(point(text.right() + px(12.), y), Modifiers::none());
    settle(cx);
    assert_eq!(markdown(&view, cx), "- [x] פריט\n");
}

#[ui::test]
fn left_and_right_follow_the_drawn_text(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "abאבc\n\nשלום\n\nend\n");
    let ids = blocks(&view, cx);
    caret(&view, cx, ids[0], 0);
    let mut stops = Vec::new();
    for _ in 0..5 {
        keys(cx, "right");
        stops.push(head(&view, cx).1);
    }
    assert_eq!(stops, [1, 2, 4, 2, 7], "over each letter once");
    // From a block that reads the other way, Left goes on.
    keys(cx, "right");
    assert_eq!(head(&view, cx), (ids[1], 0));
    keys(cx, "left left");
    assert_eq!(head(&view, cx), (ids[1], 4));
    keys(cx, "right right right");
    assert_eq!(head(&view, cx), (ids[0], 7), "Right at its start goes back");
    caret(&view, cx, ids[1], 8);
    keys(cx, "left");
    assert_eq!(head(&view, cx), (ids[2], 0));

    // Shift takes in what the arrow goes over; a range collapses to the
    // end drawn that way.
    caret(&view, cx, ids[1], 0);
    keys(cx, "shift-left shift-left");
    assert_eq!(selection(&view, cx), Selection::range(ids[1], 0, 4));
    keys(cx, "right");
    assert_eq!(head(&view, cx), (ids[1], 0));
    keys(cx, "shift-left shift-left left");
    assert_eq!(head(&view, cx), (ids[1], 4));
    keys(cx, "home");
    assert_eq!(head(&view, cx), (ids[1], 0));
    keys(cx, "end");
    assert_eq!(head(&view, cx), (ids[1], 8));
}

#[ui::test]
fn arrows_cross_cells_by_their_place_in_the_table(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "| a | אב | c |\n| --- | --- | --- |\n| d | e | f |\n");
    let table = blocks(&view, cx)[0];
    let at = |cx: &mut VisualTestContext| match selection(&view, cx) {
        Selection::CellText { cell, head, .. } => (cell, head),
        other => panic!("{other:?}"),
    };
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            let doc = state.snapshot();
            let found = doc.get(table).and_then(|block| block.content.table()).expect("a table");
            let cell = editor_model::CellKey::new(found.rows()[0], found.columns()[0].id);
            state.select(Selection::cell_caret(table, cell, 1), cx);
        })
    });
    settle(cx);
    let first = at(cx).0;
    keys(cx, "right");
    let (middle, start) = at(cx);
    assert!(middle != first && start == 0);
    keys(cx, "left left");
    assert_eq!(at(cx), (middle, 4), "on through its text");
    keys(cx, "left");
    assert_eq!(at(cx), (first, 1), "then to the cell at the left");
    keys(cx, "right right");
    let last = at(cx).0;
    assert!(last != first && last != middle);
    // With Shift, off the edge of the text the cells are selected.
    keys(cx, "left left shift-right");
    keys(cx, "shift-left shift-left shift-left");
    assert!(matches!(selection(&view, cx), Selection::Cells { .. }), "{:?}", selection(&view, cx));
}

#[ui::test]
fn a_block_dragged_by_a_handle_at_the_right_drops_in_order(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "שלום\n\nabc\n\nend\n");
    let ids = blocks(&view, cx);
    let grip = |id: BlockId, cx: &mut VisualTestContext| {
        let (row, start, _) = row(&view, id, cx);
        point((row.right() + start) * 0.5, row.top() + px(8.))
    };
    let from = grip(ids[0], cx);
    let over = row(&view, ids[1], cx).0;
    // Straight down along the right edge: after the next block, not
    // beside it.
    let to = point(from.x, over.bottom() - px(2.));
    let none = Modifiers::none();
    cx.simulate_mouse_down(from, MouseButton::Left, none);
    cx.simulate_mouse_move(to, MouseButton::Left, none);
    settle(cx);
    let line = view.read_with(cx, |view, _| view.drop_line_bounds()).expect("a line");
    assert!(line.size.width > line.size.height, "a line across: {line:?}");
    cx.simulate_mouse_up(to, MouseButton::Left, none);
    settle(cx);
    assert_eq!(markdown(&view, cx), "abc\n\nשלום\n\nend\n");
    // At the left edge it goes beside, in a column to the left.
    let from = grip(ids[0], cx);
    let over = row(&view, ids[1], cx).0;
    let to = point(over.left() + px(4.), over.center().y);
    cx.simulate_mouse_down(from, MouseButton::Left, none);
    cx.simulate_mouse_move(to, MouseButton::Left, none);
    settle(cx);
    let line = view.read_with(cx, |view, _| view.drop_line_bounds()).expect("a line");
    assert!(line.size.height > line.size.width && line.left() == over.left(), "{line:?}");
    cx.simulate_mouse_up(to, MouseButton::Left, none);
    settle(cx);
    let (moved, stayed) = (row(&view, ids[0], cx).2, row(&view, ids[1], cx).2);
    assert!(moved.right() <= stayed.left(), "side by side: {moved:?} {stayed:?}");
}

#[ui::test]
fn left_goes_on_through_blocks_without_letters(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "שלום\n\n12\n\nעולם\n");
    let ids = blocks(&view, cx);
    let empty = {
        caret(&view, cx, ids[1], 2);
        keys(cx, "enter");
        blocks(&view, cx)[2]
    };
    caret(&view, cx, ids[0], "שלום".len());
    keys(cx, "left");
    assert_eq!(head(&view, cx), (ids[1], 0));
    keys(cx, "left");
    assert_eq!(head(&view, cx), (empty, 0));
    keys(cx, "left");
    assert_eq!(head(&view, cx), (ids[2], 0));
    keys(cx, "right right");
    assert_eq!(head(&view, cx), (ids[1], 2));
    keys(cx, "right");
    assert_eq!(head(&view, cx), (ids[0], "שלום".len()));
}
