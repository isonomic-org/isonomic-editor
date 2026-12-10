// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A document opened from saved bytes reads no cell (B36): the view
//! reads the rows it draws, and the rest in the background, a slice a
//! frame. Exports, copies, duplicates and searches read what they take
//! in first, so none of them sees a cell not read yet.

use editor_gpui::{BlockAction, EditorState};
use editor_model::Selection;
use editor_store::cells_read;
use ui::{TestAppContext, point, px};

use crate::support::*;

const ROWS: u128 = 2_000;

fn saved(rows: u128, columns: u128) -> Vec<u8> {
    store_with(rows, columns, false).export_snapshot().unwrap()
}

fn last_cell() -> String {
    format!("{}.2", ROWS - 1)
}

#[ui::test]
fn a_cold_open_reads_only_the_rows_about_to_be_drawn(cx: &mut TestAppContext) {
    let bytes = saved(ROWS, 3);
    let start = cells_read();
    let state = EditorState::open(&bytes, 2).unwrap();
    assert_eq!(cells_read() - start, 0, "opening reads no cell");
    assert!(state.store().pending());
    let (view, cx) = show_held(cx, move || state);
    let pending = pending_rows(&view, cx);
    let read = ROWS as usize - pending;
    // The first screen and a little more, and nothing in the background.
    assert!(read > 10 && read < 200, "{read} rows read");
    assert!(
        !view.read_with(cx, |view, cx| view.state().read(cx).store().row_pending(TABLE, row(0)))
    );
    assert!(
        view.read_with(cx, |view, cx| view
            .state()
            .read(cx)
            .store()
            .row_pending(TABLE, row(ROWS - 1)))
    );
    assert_eq!(text(&view, cx, key(0, 2)), "0.2");
    assert!(view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(0, 0))).is_some());
}

#[ui::test]
fn the_background_read_goes_on_until_every_cell_is_read(cx: &mut TestAppContext) {
    let bytes = saved(ROWS, 3);
    let (view, cx) = show_held(cx, move || EditorState::open(&bytes, 2).unwrap());
    read_through(&view, cx);
    assert_eq!(pending_rows(&view, cx), 0);
    let full = store_with(ROWS, 3, false);
    let read = table_of(&view, cx);
    assert_eq!(read, *full.snapshot().get(TABLE).unwrap().content.table().unwrap());
}

#[ui::test]
fn exports_before_the_background_read_ends_hold_every_cell(cx: &mut TestAppContext) {
    let bytes = saved(ROWS, 3);
    let (view, cx) = show_held(cx, move || EditorState::open(&bytes, 2).unwrap());
    assert!(pending_rows(&view, cx) > 0);
    let last = last_cell();
    edit(&view, cx, |s, cx| s.select(Selection::Blocks(vec![TABLE]), cx));
    assert!(pending_rows(&view, cx) > 0);
    let (markdown, document, top, copied, saved) = view.read_with(cx, |view, cx| {
        let state = view.state().read(cx);
        let saved = state.save().unwrap();
        (state.markdown(), state.document(), state.save_top(1), state.copy(), saved)
    });
    assert!(markdown.contains(&last), "Markdown holds the last cell");
    let table = document.get(TABLE).unwrap().content.table().unwrap();
    assert_eq!(table.filled(), (ROWS * 3) as usize, "the document holds every cell");
    assert!(top.contains(&last), "the saved top holds the last cell");
    assert!(copied.unwrap().contains(&last), "a copy of the table holds the last cell");
    let mut reopened = editor_store::Store::open(document.registry().clone(), 3, &saved).unwrap();
    reopened.read_all();
    let back = reopened.snapshot();
    assert_eq!(back.get(TABLE).unwrap().content.table().unwrap().filled(), (ROWS * 3) as usize);
    // None of them read into the view's store.
    assert!(pending_rows(&view, cx) > 0);
}

#[ui::test]
fn a_copy_of_a_table_from_the_view_reads_it_whole(cx: &mut TestAppContext) {
    let bytes = saved(ROWS, 3);
    let (view, cx) = show_held(cx, move || EditorState::open(&bytes, 2).unwrap());
    edit(&view, cx, |s, cx| s.select(Selection::Blocks(vec![TABLE]), cx));
    cx.dispatch_action(editor_gpui::Copy);
    let item = cx.read_from_clipboard().expect("copied");
    assert!(item.text().unwrap().contains(&last_cell()));
    assert_eq!(pending_rows(&view, cx), 0, "the table was read whole");
}

#[ui::test]
fn duplicating_a_table_not_read_yet_copies_every_cell(cx: &mut TestAppContext) {
    let bytes = saved(ROWS, 3);
    let (view, cx) = show_held(cx, move || EditorState::open(&bytes, 2).unwrap());
    assert!(pending_rows(&view, cx) > 0);
    edit(&view, cx, |s, cx| {
        s.open_block_menu(TABLE, point(px(0.), px(0.)), cx);
        assert!(s.choose_block_action(BlockAction::Duplicate, cx));
    });
    let doc = view.read_with(cx, |view, cx| view.state().read(cx).document());
    let tables: Vec<_> = doc
        .flat()
        .into_iter()
        .filter(|id| doc.get(*id).is_some_and(|b| b.kind.is("table")))
        .collect();
    assert_eq!(tables.len(), 2);
    for id in tables {
        let table = doc.get(id).unwrap().content.table().unwrap();
        assert_eq!(table.filled(), (ROWS * 3) as usize, "table {id}");
    }
}

#[ui::test]
fn finding_past_a_table_reads_the_rows_it_steps_over(cx: &mut TestAppContext) {
    let bytes = saved(ROWS, 3);
    let (view, cx) = show_held(cx, move || EditorState::open(&bytes, 2).unwrap());
    assert!(pending_rows(&view, cx) > 0);
    edit(&view, cx, |s, cx| s.find("after", cx));
    assert_eq!(pending_rows(&view, cx), 0);
    let found =
        view.read_with(cx, |view, cx| view.state().read(cx).found().map(|f| f.matches().len()));
    assert_eq!(found, Some(1));
    assert_eq!(selection(&view, cx), Selection::range(AFTER, 0, 5));
}

#[ui::test]
fn a_cell_far_down_held_back_shows_once_it_is_read(cx: &mut TestAppContext) {
    // 600 rows of two cells under a limit of 500 cells: the cells past
    // the 500th are held back, which a cold open does not know until it
    // reads them.
    let bytes = saved(600, 2);
    let make = move || {
        let registry = std::sync::Arc::new(editor_blocks::standard_registry());
        let limits = editor_model::Limits { table_cells: 500, ..editor_model::Limits::DEFAULT };
        let store = editor_store::Store::open_with_limits(registry, 2, &bytes, limits).unwrap();
        EditorState::over(store)
    };
    let (view, cx) = show_held(cx, make);
    let flag = |view: &ui::Entity<editor_gpui::EditorView>, cx: &mut ui::VisualTestContext| {
        view.read_with(cx, |view, cx| view.state().read(cx).snapshot().over_limit(TABLE))
    };
    assert!(pending_rows(&view, cx) > 0);
    assert_eq!(flag(&view, cx), None, "not known yet");
    assert!(!table_of(&view, cx).held_back(key(0, 0)));
    // A caret put in a cell far down: its row is read, with the rows
    // before it, the cell turns out held back, and it is selected whole.
    edit(&view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(590, 1), 0), cx));
    assert!(table_of(&view, cx).held_back(key(590, 1)));
    assert_eq!(selection(&view, cx), Selection::cell(TABLE, key(590, 1)));
    read_through(&view, cx);
    assert_eq!(flag(&view, cx), Some("table cells"));
    let table = table_of(&view, cx);
    assert!(table.held_back(key(599, 1)) && !table.held_back(key(10, 0)));
    assert_eq!(table.filled(), 500);
}

#[ui::test]
fn the_background_read_goes_past_rows_of_cleared_cells(cx: &mut TestAppContext) {
    // The first 1,000 rows hold cell objects whose text was cleared: a
    // slice of them reads nothing that shows, and the read goes on.
    let mut store = store_with(1_200, 2, false);
    let cleared: Vec<editor_model::Op> = (0..1_000)
        .flat_map(|r| (0..2).map(move |c| (r, c)))
        .map(|(r, c)| editor_model::Op::ReplaceCellText {
            table: TABLE,
            cell: key(r, c),
            range: 0..format!("{r}.{c}").len(),
            with: editor_model::InlineText::plain(""),
        })
        .collect();
    store.apply(&tx(cleared), None).unwrap();
    let bytes = store.export_snapshot().unwrap();
    let (view, cx) = show_held(cx, move || EditorState::open(&bytes, 2).unwrap());
    assert!(pending_rows(&view, cx) > 0);
    // Let go, the read goes on by itself, a frame asking for the next
    // slice, with no frame drawn from outside.
    view.update(cx, |view, cx| view.hold_background_reads(false, cx));
    cx.run_until_parked();
    assert_eq!(pending_rows(&view, cx), 0);
    assert_eq!(text(&view, cx, key(1_199, 1)), "1199.1");
    assert_eq!(table_of(&view, cx).filled(), 200 * 2);
}

/// Cells of rows `r0` and `r0 + 1`, columns 0 and 1, of a table opened
/// cold, with the background read held: those rows are not read yet.
fn cold_with_cells(
    cx: &mut TestAppContext,
    r0: u128,
) -> (ui::Entity<editor_gpui::EditorView>, &mut ui::VisualTestContext) {
    let bytes = saved(ROWS, 3);
    let (view, cx) = show_held(cx, move || EditorState::open(&bytes, 2).unwrap());
    let pending =
        view.read_with(cx, |view, cx| view.state().read(cx).store().row_pending(TABLE, row(r0)));
    assert!(pending, "row {r0} is not read yet");
    let cells = Selection::Cells {
        table: TABLE,
        rows: vec![row(r0), row(r0 + 1)],
        columns: vec![col(0), col(1)],
    };
    edit(&view, cx, |s, cx| s.select(cells, cx));
    (view, cx)
}

#[ui::test]
fn edits_over_cells_in_rows_not_read_yet_read_them_first(cx: &mut TestAppContext) {
    use crate::common::{keys, type_text};
    // A mark over all their text.
    let (view, cx) = cold_with_cells(cx, 1_500);
    keys(cx, "secondary-b");
    let cell = table_of(&view, cx).cell(key(1_501, 1)).cloned().unwrap();
    assert_eq!(cell.text(), "1501.1");
    assert!(cell.runs().iter().all(|run| run.marks.has(editor_model::MarkKind::Bold)));
    // Clearing them.
    let (view, cx) = cold_with_cells(cx, 1_500);
    keys(cx, "backspace");
    assert_eq!(
        (text(&view, cx, key(1_500, 0)), text(&view, cx, key(1_501, 1))),
        (String::new(), String::new())
    );
    assert_eq!(text(&view, cx, key(1_500, 2)), "1500.2", "the cells not selected keep their text");
    // Typing over them through the platform's input.
    let (view, cx) = cold_with_cells(cx, 1_500);
    type_text(cx, "z");
    assert_eq!(text(&view, cx, key(1_500, 0)), "z", "replaced, not put before the text");
    assert_eq!(text(&view, cx, key(1_501, 1)), "1501.1");
    // Growing them with Shift into rows not read yet.
    let (view, cx) = cold_with_cells(cx, 1_500);
    keys(cx, "shift-down shift-right");
    let Selection::Cells { rows, columns, .. } = selection(&view, cx) else { panic!() };
    assert_eq!(
        (rows, columns),
        (vec![row(1_500), row(1_501), row(1_502)], vec![col(0), col(1), col(2)])
    );
}
