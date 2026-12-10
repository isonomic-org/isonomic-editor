// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Selecting cells with the pointer and across a table (B37): a drag in
//! a cell, to other cells and out of the table, a Shift-click, a text
//! selection that takes a table whole, how selected cells are drawn,
//! and a selection of cells that another replica's row moves and
//! removals leave in place.

use std::sync::Arc;

use editor_gpui::{EditorState, EditorView};
use editor_model::{BlockDraft, BlockId, InlineText, Op, Position, Selection, kinds};
use editor_store::Store;
use ui::{
    Bounds, Entity, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Point, TestAppContext, VisualTestContext, point, px,
};

use crate::common::{keys, settle};
use crate::support::*;

const BEFORE: BlockId = BlockId(9);

/// The table of [`store_with`] with a paragraph before it too.
fn between(rows: u128, columns: u128) -> Store {
    let mut store = store_with(rows, columns, false);
    let before = BlockDraft::new(BEFORE, kinds::PARAGRAPH).text(InlineText::plain("before"));
    let op = Op::InsertBlock { parent: None, index: 0, block: before };
    store.apply(&tx(vec![op]), None).unwrap();
    store
}

fn bounds(
    view: &Entity<EditorView>,
    cx: &mut VisualTestContext,
    r: u128,
    c: u128,
) -> Bounds<Pixels> {
    view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(r, c))).expect("drawn")
}

/// A point on the first line of a cell's text, `x` into it.
fn in_cell(
    view: &Entity<EditorView>,
    cx: &mut VisualTestContext,
    r: u128,
    c: u128,
    x: f32,
) -> Point<Pixels> {
    let at = bounds(view, cx, r, c);
    point(at.origin.x + px(x), at.origin.y + px(4.))
}

fn down(cx: &mut VisualTestContext, at: Point<Pixels>, modifiers: Modifiers) {
    let button = MouseButton::Left;
    cx.simulate_event(MouseDownEvent {
        position: at,
        button,
        click_count: 1,
        modifiers,
        ..Default::default()
    });
    settle(cx);
}

fn drag(cx: &mut VisualTestContext, to: Point<Pixels>) {
    let pressed_button = Some(MouseButton::Left);
    cx.simulate_event(MouseMoveEvent { position: to, pressed_button, ..Default::default() });
    settle(cx);
}

fn up(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_event(MouseUpEvent {
        position: at,
        button: MouseButton::Left,
        ..Default::default()
    });
    settle(cx);
}

fn cells(rows: &[u128], columns: &[u128]) -> Selection {
    Selection::Cells {
        table: TABLE,
        rows: rows.iter().map(|r| row(*r)).collect(),
        columns: columns.iter().map(|c| col(*c)).collect(),
    }
}

#[ui::test]
fn a_drag_selects_text_in_a_cell_then_cells_then_blocks(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 3, false)));
    let start = in_cell(&view, cx, 0, 0, 1.);
    down(cx, start, Modifiers::none());
    assert_eq!(selection(&view, cx), Selection::cell_caret(TABLE, key(0, 0), 0));
    // In the same cell: its text.
    let end = bounds(&view, cx, 0, 0);
    drag(cx, point(end.origin.x + end.size.width + px(1.), start.y));
    assert_eq!(selection(&view, cx), Selection::cell_range(TABLE, key(0, 0), 0, 3));
    // To another cell: the cells between.
    let to = in_cell(&view, cx, 1, 2, 1.);
    drag(cx, to);
    assert_eq!(selection(&view, cx), cells(&[0, 1], &[0, 1, 2]));
    let to = in_cell(&view, cx, 1, 1, 1.);
    drag(cx, to);
    assert_eq!(selection(&view, cx), cells(&[0, 1], &[0, 1]), "and shrinks back");
    // Back in the first cell: its text again.
    drag(cx, start);
    assert!(matches!(selection(&view, cx), Selection::CellText { cell, .. } if cell == key(0, 0)));
    // Out of the table: the table and the blocks up to the pointer.
    let after = view.read_with(cx, |view, _| view.caret_point(Position::new(AFTER, 2))).unwrap();
    drag(cx, after + point(px(0.), px(4.)));
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![TABLE, AFTER]));
    up(cx, after);
    // Once let go, moving the pointer selects nothing more.
    cx.simulate_event(MouseMoveEvent {
        position: start,
        pressed_button: None,
        ..Default::default()
    });
    settle(cx);
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![TABLE, AFTER]));
}

#[ui::test]
fn a_shift_click_selects_the_cells_from_the_caret(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 3, false)));
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(2, 2), 1), cx));
    let at = in_cell(&view, cx, 1, 0, 1.);
    down(cx, at, Modifiers::shift());
    up(cx, at);
    assert_eq!(selection(&view, cx), cells(&[2, 1], &[2, 1, 0]));
    // In the caret's own cell, a range of its text.
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(2, 2), 1), cx));
    let end = bounds(&view, cx, 2, 2);
    let at = point(end.origin.x + end.size.width + px(1.), end.origin.y + px(4.));
    down(cx, at, Modifiers::shift());
    up(cx, at);
    assert_eq!(selection(&view, cx), Selection::cell_range(TABLE, key(2, 2), 1, 3));
}

#[ui::test]
fn a_text_selection_from_outside_takes_the_table_whole(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(between(2, 2)));
    let before_end = Position::new(BEFORE, 6);
    let whole = Selection::Text { anchor: before_end, head: Position::new(AFTER, 0) };
    // By the keys.
    edit(&view, cx, |s, cx| s.select(Selection::caret(BEFORE, 6), cx));
    keys(cx, "shift-right");
    assert_eq!(selection(&view, cx), whole);
    edit(&view, cx, |s, cx| s.select(Selection::caret(BEFORE, 6), cx));
    keys(cx, "shift-down");
    assert!(matches!(selection(&view, cx), Selection::Text { head, .. } if head.block == AFTER));
    // By a drag that reaches a cell.
    let from = view.read_with(cx, |view, _| view.caret_point(before_end)).unwrap();
    down(cx, from + point(px(0.), px(4.)), Modifiers::none());
    let to = in_cell(&view, cx, 0, 1, 1.);
    drag(cx, to);
    assert_eq!(selection(&view, cx), whole);
    up(cx, from);
    // Every cell is drawn selected.
    for (r, c) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        assert!(view.read_with(cx, |view, cx| view.cell_shown_selected(TABLE, key(r, c), cx)));
    }
    // Deleting it removes the table with the blocks around it.
    keys(cx, "backspace");
    let doc = view.read_with(cx, |view, cx| view.state().read(cx).snapshot());
    assert!(!doc.contains(TABLE));
    let first = doc.root()[0];
    assert_eq!(doc.get(first).unwrap().content.text(), "beforeafter");
    // From below, the head goes to the end of the block above.
    edit(&view, cx, |s, cx| s.undo(cx));
    edit(&view, cx, |s, cx| s.select(Selection::caret(AFTER, 0), cx));
    keys(cx, "shift-left");
    let up_over = Selection::Text { anchor: Position::new(AFTER, 0), head: before_end };
    assert_eq!(selection(&view, cx), up_over);
}

#[ui::test]
fn selected_cells_are_drawn_selected_and_no_others(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 3, false)));
    edit(&view, cx, |s, cx| s.select(cells(&[0, 1], &[1, 2]), cx));
    for r in 0..3 {
        for c in 0..3 {
            let shown =
                view.read_with(cx, |view, cx| view.cell_shown_selected(TABLE, key(r, c), cx));
            assert_eq!(shown, r < 2 && c > 0, "{r}.{c}");
        }
    }
    // A caret in a cell selects no cell.
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(0, 1), 0), cx));
    assert!(!view.read_with(cx, |view, cx| view.cell_shown_selected(TABLE, key(0, 1), cx)));
    // The table as a block: every cell.
    edit(&view, cx, |s, cx| s.select(Selection::Blocks(vec![TABLE]), cx));
    assert!(view.read_with(cx, |view, cx| view.cell_shown_selected(TABLE, key(2, 0), cx)));
}

/// Runs `ops` on `other` and merges what it made into the view's state.
fn from_other(
    view: &Entity<EditorView>,
    other: &mut Store,
    ops: Vec<Op>,
    cx: &mut VisualTestContext,
) {
    let version = view.read_with(cx, |view, cx| view.state().read(cx).store().version());
    other.apply(&tx(ops), None).unwrap();
    let updates = other.export_since(&version).unwrap();
    edit(view, cx, |s, cx| {
        s.merge(&updates, cx).expect("merges");
    });
}

#[ui::test]
fn selected_cells_survive_a_remote_row_move_and_row_removal(cx: &mut TestAppContext) {
    let store = store_with(4, 3, false);
    let bytes = store.export_snapshot().unwrap();
    let registry: Arc<_> = store.snapshot().registry().clone();
    let mut other = Store::open(registry, 2, &bytes).unwrap();
    other.read_all();
    let (view, cx) = show(cx, move || EditorState::over(store));
    let selected = cells(&[0, 1, 2], &[0, 1]);
    edit(&view, cx, |s, cx| s.select(selected.clone(), cx));
    // Row 1 moves to the end on another replica: the same cells stay
    // selected, wherever their rows now are.
    from_other(&view, &mut other, vec![Op::MoveRow { table: TABLE, row: row(1), index: 3 }], cx);
    assert_eq!(selection(&view, cx), selected);
    assert!(view.read_with(cx, |view, cx| view.cell_shown_selected(TABLE, key(1, 1), cx)));
    // Row 2 is removed there: it leaves the selection, the rest stays.
    from_other(&view, &mut other, vec![Op::RemoveRow { table: TABLE, row: row(2) }], cx);
    assert_eq!(selection(&view, cx), cells(&[0, 1], &[0, 1]));
    // A column too.
    let column = Op::RemoveColumn { table: TABLE, column: col(0) };
    from_other(&view, &mut other, vec![column], cx);
    assert_eq!(selection(&view, cx), cells(&[0, 1], &[1]));
    // With every selected row gone, the table is selected as a block.
    let gone = vec![
        Op::RemoveRow { table: TABLE, row: row(0) },
        Op::RemoveRow { table: TABLE, row: row(1) },
    ];
    from_other(&view, &mut other, gone, cx);
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![TABLE]));
}

#[ui::test]
fn a_double_click_selects_a_word_in_a_cell_and_a_triple_click_its_text(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(2, 2, false)));
    let with = InlineText::plain("two words");
    let op = Op::ReplaceCellText { table: TABLE, cell: key(1, 0), range: 0..3, with };
    edit(&view, cx, |s, cx| {
        s.apply(tx(vec![op]), cx);
    });
    let cell = bounds(&view, cx, 1, 0);
    let at = point(cell.origin.x + cell.size.width - px(2.), cell.origin.y + px(4.));
    for (count, want) in [(2, (4, 9)), (3, (0, 9))] {
        let button = MouseButton::Left;
        cx.simulate_event(MouseDownEvent {
            position: at,
            button,
            click_count: count,
            ..Default::default()
        });
        cx.simulate_event(MouseUpEvent {
            position: at,
            button,
            click_count: count,
            ..Default::default()
        });
        settle(cx);
        let Selection::CellText { cell, anchor, head, .. } = selection(&view, cx) else { panic!() };
        assert_eq!(
            (cell, anchor.min(head), anchor.max(head)),
            (key(1, 0), want.0, want.1),
            "{count}"
        );
    }
}

#[ui::test]
fn a_caret_whose_row_another_replica_removes_goes_to_the_row_left_in_its_column(
    cx: &mut TestAppContext,
) {
    let store = store_with(3, 3, false);
    let bytes = store.export_snapshot().unwrap();
    let registry: Arc<_> = store.snapshot().registry().clone();
    let mut other = Store::open(registry, 2, &bytes).unwrap();
    other.read_all();
    let (view, cx) = show(cx, move || EditorState::over(store));
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(1, 2), 2), cx));
    from_other(&view, &mut other, vec![Op::RemoveRow { table: TABLE, row: row(1) }], cx);
    // The nearest row left, in the same column, at the start of its text.
    assert_eq!(selection(&view, cx), Selection::cell_caret(TABLE, key(2, 2), 0));
    // Typing goes there, and the view draws it.
    crate::common::type_text(cx, "!");
    assert_eq!(text(&view, cx, key(2, 2)), "!2.2");
    assert!(view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(2, 2))).is_some());
}
