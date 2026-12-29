// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A table drawn as rows of cells: one row of the index per table row,
//! one text leaf per cell, the caret and typing in a cell, input methods,
//! and the budgets of B38 as counters.

use editor_gpui::{EditorState, EditorView};
use editor_model::{Affinity, BlockDraft, InlineText, Op, Selection, TableDraft};
use editor_store::Store;
use ui::{Entity, EntityInputHandler, Modifiers, TestAppContext, VisualTestContext, point, px};

use crate::common::{keys, settle, type_text};
use crate::support::*;

fn caret(cell: editor_model::CellKey, offset: usize) -> Selection {
    Selection::cell_caret(TABLE, cell, offset)
}

fn click_cell(view: &Entity<EditorView>, cx: &mut VisualTestContext, cell: editor_model::CellKey) {
    let bounds = view.read_with(cx, |view, _| view.cell_bounds(TABLE, cell)).expect("drawn");
    // Right of the text, on its line: the caret goes to its end.
    let at = point(bounds.origin.x + bounds.size.width - px(1.), bounds.origin.y + px(4.));
    cx.simulate_click(at, Modifiers::none());
    settle(cx);
}

#[ui::test]
fn a_table_is_a_row_per_table_row_and_a_leaf_per_cell(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 2, true)));
    let (listed, rows) = view.read_with(cx, |view, _| (view.listed_count(), view.listed_rows()));
    assert_eq!(listed, 3 + 1, "three table rows and the paragraph");
    assert_eq!(rows, vec![TABLE, AFTER], "the table is listed once as a block");
    for r in 0..3 {
        for c in 0..2 {
            let drawn = view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(r, c)));
            assert!(drawn.is_some(), "cell {r}.{c} is a leaf");
        }
    }
    // Cells of a row sit side by side, rows one under the other.
    let at = |cx: &mut VisualTestContext, r, c| {
        view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(r, c))).unwrap().origin
    };
    let (a, b, below) = (at(cx, 0, 0), at(cx, 0, 1), at(cx, 1, 0));
    assert!(b.x > a.x && (b.y - a.y).abs() < px(1.), "{a:?} {b:?}");
    assert!(below.y > a.y, "{a:?} {below:?}");
}

#[ui::test]
fn a_click_in_a_cell_puts_the_caret_there_and_typing_goes_in(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 2, false)));
    click_cell(&view, cx, key(1, 1));
    assert_eq!(selection(&view, cx), caret(key(1, 1), 3));
    type_text(cx, "!");
    assert_eq!(text(&view, cx, key(1, 1)), "1.1!");
    assert_eq!(selection(&view, cx), caret(key(1, 1), 4));
    keys(cx, "backspace backspace");
    assert_eq!(text(&view, cx, key(1, 1)), "1.");
    // The caret is drawn in the cell.
    let caret = view.read_with(cx, |view, cx| view.head_point(cx));
    assert!(caret.is_none(), "a cell's caret is not a block's head");
    let cell = view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(1, 1))).unwrap();
    assert!(cell.size.width > px(0.));
    // Nothing else changed.
    assert_eq!(text(&view, cx, key(1, 0)), "1.0");
}

#[ui::test]
fn typing_in_a_ten_thousand_row_table_projects_one_leaf_and_lists_no_rows(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(10_000, 2, false)));
    assert_eq!(view.read_with(cx, |view, _| view.listed_count()), 10_001);
    edit(&view, cx, |s, cx| s.select(caret(key(2, 1), 3), cx));
    let before = counts(&view, cx);
    assert!(before.cells > 4, "the first frame projects the cells in view");
    assert_eq!(before.rows, 10_000, "the table's rows were listed once");
    for _ in 0..5 {
        edit(&view, cx, |s, cx| s.insert_text("x", cx));
    }
    let after = counts(&view, cx);
    assert_eq!(after.cells - before.cells, 5, "one leaf a keystroke");
    assert_eq!(after.nodes, before.nodes, "no block projected");
    assert_eq!(after.rows, before.rows, "no table row listed");
    assert_eq!(after.orders, before.orders, "the rows are kept whole");
    assert_eq!(text(&view, cx, key(2, 1)), "2.1xxxxx");
    // A frame with nothing changed projects nothing.
    view.update(cx, |_, cx| cx.notify());
    settle(cx);
    assert_eq!(counts(&view, cx), after);
}

#[ui::test]
fn a_remote_keystroke_in_a_cell_projects_one_leaf_and_lists_no_rows(cx: &mut TestAppContext) {
    let store = store_with(2_000, 2, false);
    let bytes = store.export_snapshot().unwrap();
    let mut other = Store::open(store.snapshot().registry().clone(), 2, &bytes).unwrap();
    other.read_all();
    let (view, cx) = show(cx, || EditorState::over(store));
    edit(&view, cx, |s, cx| s.select(caret(key(1, 1), 0), cx));
    let before = counts(&view, cx);
    let version = view.read_with(cx, |view, cx| view.state().read(cx).store().version());
    let typed = Op::ReplaceCellText {
        table: TABLE,
        cell: key(1, 0),
        range: 0..0,
        with: InlineText::plain(">"),
    };
    other.apply(&tx(vec![typed]), None).unwrap();
    let updates = other.export_since(&version).unwrap();
    edit(&view, cx, |s, cx| {
        s.merge(&updates, cx).unwrap();
    });
    let after = counts(&view, cx);
    assert_eq!(text(&view, cx, key(1, 0)), ">1.0");
    assert_eq!(after.cells - before.cells, 1, "one leaf");
    assert_eq!(after.rows, before.rows, "no table row listed");
    assert_eq!(after.nodes, before.nodes, "no block projected");
}

#[ui::test]
fn a_row_inserted_lists_the_rows_of_its_table_again(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 2, false)));
    edit(&view, cx, |s, cx| s.select(caret(key(0, 0), 0), cx));
    let before = counts(&view, cx);
    let insert = Op::InsertRow { table: TABLE, index: 1, row: row(77) };
    edit(&view, cx, |s, cx| assert!(s.apply(tx(vec![insert]), cx)));
    let after = counts(&view, cx);
    assert_eq!(after.rows - before.rows, 4, "the table's rows, listed again");
    assert_eq!(view.read_with(cx, |view, _| view.listed_count()), 4 + 1);
    let drawn = view.read_with(cx, |view, _| {
        view.cell_bounds(TABLE, editor_model::CellKey::new(row(77), col(1)))
    });
    assert!(drawn.is_some(), "the new row's cells are leaves");
    // Undo takes it out and lists them again.
    edit(&view, cx, |s, cx| s.undo(cx));
    assert_eq!(view.read_with(cx, |view, _| view.listed_count()), 3 + 1);
}

/// Sends one update of a composition, as an input method does.
fn mark(view: &Entity<EditorView>, cx: &mut VisualTestContext, text: &str) {
    view.update_in(cx, |view, window, cx| {
        view.replace_and_mark_text_in_range(None, text, None, window, cx);
    });
}

#[ui::test]
fn a_composition_in_a_cell_is_one_undo_step(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 2, false)));
    click_cell(&view, cx, key(2, 0));
    let can_undo = view.read_with(cx, |view, cx| view.state().read(cx).can_undo());
    mark(&view, cx, "k");
    mark(&view, cx, "ka");
    let marked = view.update_in(cx, |view, window, cx| view.marked_text_range(window, cx));
    assert_eq!(marked, Some(3..5), "the marked text is in the cell");
    view.update_in(cx, |view, window, cx| view.replace_text_in_range(None, "\u{304b}", window, cx));
    settle(cx);
    assert_eq!(text(&view, cx, key(2, 0)), "2.0\u{304b}");
    assert_eq!(selection(&view, cx), caret(key(2, 0), 6));
    edit(&view, cx, |s, cx| s.undo(cx));
    assert_eq!(text(&view, cx, key(2, 0)), "2.0", "one step takes the composition back");
    let left = view.read_with(cx, |view, cx| view.state().read(cx).can_undo());
    assert_eq!(left, can_undo, "and no other step was made");
}

#[ui::test]
fn a_composition_in_a_cell_follows_a_row_inserted_above_it(cx: &mut TestAppContext) {
    let store = store_with(3, 2, false);
    let bytes = store.export_snapshot().unwrap();
    let mut other = Store::open(store.snapshot().registry().clone(), 2, &bytes).unwrap();
    let (view, cx) = show(cx, || EditorState::over(store));
    click_cell(&view, cx, key(1, 1));
    mark(&view, cx, "ni");
    let version = view.read_with(cx, |view, cx| view.state().read(cx).store().version());
    other.apply(&tx(vec![Op::InsertRow { table: TABLE, index: 0, row: row(50) }]), None).unwrap();
    let typed = Op::ReplaceCellText {
        table: TABLE,
        cell: key(1, 1),
        range: 0..0,
        with: InlineText::plain("<"),
    };
    other.apply(&tx(vec![typed]), None).unwrap();
    let updates = other.export_since(&version).unwrap();
    edit(&view, cx, |s, cx| {
        s.merge(&updates, cx).unwrap();
    });
    let marked = view.update_in(cx, |view, window, cx| view.marked_text_range(window, cx));
    assert_eq!(marked, Some(4..6), "the marked text moved along in its cell");
    view.update_in(cx, |view, window, cx| view.replace_text_in_range(None, "\u{4f60}", window, cx));
    settle(cx);
    assert_eq!(text(&view, cx, key(1, 1)), "<1.1\u{4f60}");
}

#[ui::test]
fn an_empty_table_offers_its_first_cell(cx: &mut TestAppContext) {
    let make = || {
        let registry = std::sync::Arc::new(editor_blocks::standard_registry());
        let mut store = Store::new(registry, 1);
        let table = BlockDraft::new(TABLE, "table").table(TableDraft::new(vec![], vec![]));
        let op = Op::InsertBlock { parent: None, index: 0, block: table };
        store.apply(&tx(vec![op]), None).unwrap();
        EditorState::over(store)
    };
    let (view, cx) = show(cx, make);
    let rows = view.read_with(cx, |view, _| view.listed_count());
    assert_eq!(rows, 1, "one row for the empty table");
    let bounds = view.read_with(cx, |view, _| view.row_bounds(TABLE)).expect("drawn");
    cx.simulate_click(bounds.center(), Modifiers::none());
    settle(cx);
    let found = table_of(&view, cx);
    assert_eq!((found.rows().len(), found.columns().len()), (1, 1));
    let cell = editor_model::CellKey::new(found.rows()[0], found.columns()[0].id);
    assert_eq!(selection(&view, cx), caret(cell, 0));
    type_text(cx, "first");
    assert_eq!(text(&view, cx, cell), "first");
    // One undo step took the row and the column; the next the text.
    edit(&view, cx, |s, cx| s.undo(cx));
    edit(&view, cx, |s, cx| s.undo(cx));
    let found = table_of(&view, cx);
    assert_eq!((found.rows().len(), found.columns().len()), (0, 0));
}

#[ui::test]
fn a_held_back_cell_takes_no_caret(cx: &mut TestAppContext) {
    let make = || {
        let full = store_with(3, 2, false);
        let bytes = full.export_snapshot().unwrap();
        let limits = editor_model::Limits { table_cells: 4, ..editor_model::Limits::DEFAULT };
        let registry = full.snapshot().registry().clone();
        let mut store = Store::open_with_limits(registry, 2, &bytes, limits).unwrap();
        store.read_all();
        EditorState::over(store)
    };
    let (view, cx) = show(cx, make);
    assert!(table_of(&view, cx).held_back(key(2, 0)));
    assert!(view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(2, 0))).is_none());
    // The held-back cells are in the last row, under the row above.
    let above = view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(1, 0))).unwrap();
    cx.simulate_click(point(above.origin.x + px(4.), above.bottom() + px(12.)), Modifiers::none());
    settle(cx);
    assert_eq!(selection(&view, cx), Selection::cell(TABLE, key(2, 0)));
    // A caret put there by hand is taken out too.
    edit(&view, cx, |s, cx| {
        let into = Selection::CellText {
            table: TABLE,
            cell: key(2, 1),
            anchor: 0,
            head: 0,
            affinity: Affinity::After,
        };
        s.select(into, cx);
    });
    assert_eq!(selection(&view, cx), Selection::cell(TABLE, key(2, 1)));
}

#[ui::test]
fn table_menu_shortcuts_leave_cell_composition_alone(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 2, false)));
    let cell = key(2, 0);
    click_cell(&view, cx, cell);
    mark(&view, cx, "ka");
    settle(cx);
    let before = selection(&view, cx);
    assert_eq!(before, caret(cell, 5));
    for shortcut in ["secondary-alt-r", "secondary-alt-c"] {
        keys(cx, shortcut);
        assert!(view.read_with(cx, |v, cx| v.state().read(cx).block_menu().is_none()));
        assert_eq!(selection(&view, cx), before);
        let marked = view.update_in(cx, |v, window, cx| v.marked_text_range(window, cx));
        assert_eq!(marked, Some(3..5));
        assert_eq!(text(&view, cx, cell), "2.0ka");
    }
    view.update_in(cx, |view, window, cx| view.replace_text_in_range(None, "か", window, cx));
    settle(cx);
    assert_eq!(text(&view, cx, cell), "2.0か");
}
