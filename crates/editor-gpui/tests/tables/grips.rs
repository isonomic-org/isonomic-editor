// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Grips, add bars and the table's menus (B39): what shows, what a
//! press selects, every row of the row and column menus and the header
//! switches, each one undo step.

use editor_gpui::{EditorState, EditorView, Preset, TableChrome};
use editor_model::{Align, CellKey, Selection};
use ui::{Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext};

use crate::common::settle;
use crate::support::*;

fn chrome(
    view: &Entity<EditorView>,
    cx: &mut VisualTestContext,
    piece: TableChrome,
) -> Option<ui::Bounds<Pixels>> {
    view.read_with(cx, |view, _| view.table_chrome_bounds(TABLE, piece))
}

fn caret(view: &Entity<EditorView>, cx: &mut VisualTestContext, r: u128, c: u128) {
    edit(view, cx, |s, cx| s.select(Selection::cell_caret(TABLE, key(r, c), 0), cx));
}

fn press(view: &Entity<EditorView>, cx: &mut VisualTestContext, piece: TableChrome, shift: bool) {
    let at = chrome(view, cx, piece).unwrap_or_else(|| panic!("{piece:?} is drawn")).center();
    let modifiers = if shift { Modifiers::shift() } else { Modifiers::none() };
    cx.simulate_click(at, modifiers);
    settle(cx);
}

fn hover(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None::<MouseButton>, Modifiers::none());
    settle(cx);
}

fn rows_of_menu(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<String> {
    view.read_with(cx, |view, cx| {
        let rows = view.state().read(cx).open_block_menu_rows();
        rows.into_iter().map(|(title, _)| title.to_string()).collect()
    })
}

/// Presses the open menu's row of this title.
fn choose(view: &Entity<EditorView>, cx: &mut VisualTestContext, title: &str) {
    view.update(cx, |view, cx| {
        let rows = view.state().read(cx).open_block_menu_rows();
        let (_, action) = rows.into_iter().find(|(t, _)| t == title).expect("a row of that title");
        view.press_block_action(action, cx);
    });
    settle(cx);
}

fn ids(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> (Vec<u128>, Vec<u128>) {
    let table = table_of(view, cx);
    (table.rows().iter().map(|r| r.0).collect(), table.columns().iter().map(|c| c.id.0).collect())
}

fn undo(view: &Entity<EditorView>, cx: &mut VisualTestContext) {
    edit(view, cx, |s, cx| s.undo(cx));
}

#[ui::test]
fn the_caret_shows_its_row_and_column_grips(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 3, false)));
    assert!(chrome(&view, cx, TableChrome::RowGrip(row(1))).is_none(), "nothing before a caret");
    caret(&view, cx, 1, 2);
    let grip = chrome(&view, cx, TableChrome::RowGrip(row(1))).expect("the caret's row grip");
    let cell = view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(1, 0))).unwrap();
    assert!(grip.left() <= cell.left() && grip.top() >= cell.top() - grip.size.height);
    let top = chrome(&view, cx, TableChrome::ColumnGrip(col(2))).expect("its column grip");
    let first = view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(0, 2))).unwrap();
    assert!(top.bottom() <= first.top(), "over the table's top edge");
    assert!(chrome(&view, cx, TableChrome::RowGrip(row(0))).is_none());
    assert!(chrome(&view, cx, TableChrome::AddRow).is_none(), "bars show on hover");
}

#[ui::test]
fn hovering_shows_the_grips_there_and_the_add_bars(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 3, false)));
    let cell = view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(2, 1))).unwrap();
    hover(cx, cell.center());
    assert!(chrome(&view, cx, TableChrome::RowGrip(row(2))).is_some());
    assert!(chrome(&view, cx, TableChrome::ColumnGrip(col(1))).is_some());
    let add_row = chrome(&view, cx, TableChrome::AddRow).expect("the add-row bar");
    assert!(add_row.top() >= cell.bottom(), "under the last row");
    let add_column = chrome(&view, cx, TableChrome::AddColumn).expect("the add-column bar");
    let last = view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(2, 2))).unwrap();
    assert!(add_column.left() >= last.right(), "right of the last column");
    hover(cx, ui::point(cell.center().x, cell.center().y + Pixels::from(2_000.)));
    assert!(chrome(&view, cx, TableChrome::AddRow).is_none(), "gone with the pointer");
}

#[ui::test]
fn the_add_bars_add_a_row_and_a_column_in_one_step_each(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(2, 2, false)));
    let cell = view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(1, 1))).unwrap();
    hover(cx, cell.center());
    press(&view, cx, TableChrome::AddRow, false);
    assert_eq!(table_of(&view, cx).rows().len(), 3);
    hover(cx, cell.center());
    press(&view, cx, TableChrome::AddColumn, false);
    assert_eq!(table_of(&view, cx).columns().len(), 3);
    undo(&view, cx);
    assert_eq!(table_of(&view, cx).columns().len(), 2);
    undo(&view, cx);
    assert_eq!(table_of(&view, cx).rows().len(), 2);
}

#[ui::test]
fn a_grip_selects_its_row_and_opens_the_row_menu(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 2, false)));
    caret(&view, cx, 0, 0);
    press(&view, cx, TableChrome::RowGrip(row(0)), false);
    let whole = |rows: Vec<u128>| Selection::Cells {
        table: TABLE,
        rows: rows.into_iter().map(row).collect(),
        columns: vec![col(0), col(1)],
    };
    assert_eq!(selection(&view, cx), whole(vec![0]));
    let titles: Vec<String> = editor_gpui::ROW_MENU.iter().map(|(t, ..)| t.to_string()).collect();
    assert_eq!(rows_of_menu(&view, cx), titles);
    // Shift on another row's grip extends from the selected one.
    edit(&view, cx, |s, cx| s.close_block_menu(cx));
    let cell = view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(2, 1))).unwrap();
    hover(cx, cell.center());
    press(&view, cx, TableChrome::RowGrip(row(2)), true);
    assert_eq!(selection(&view, cx), whole(vec![0, 1, 2]));
}

/// Opens the row menu on row `r` of a fresh three by two table and
/// presses `title`; the table's row IDs after, and after one undo.
fn row_menu(cx: &mut TestAppContext, r: u128, title: &str) -> (Vec<u128>, editor_model::Table) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 2, false)));
    let before = table_of(&view, cx);
    caret(&view, cx, r, 0);
    press(&view, cx, TableChrome::RowGrip(row(r)), false);
    choose(&view, cx, title);
    let after = table_of(&view, cx);
    undo(&view, cx);
    assert_eq!(table_of(&view, cx), before, "{title}: one undo step");
    (ids(&view, cx).0, after)
}

#[ui::test]
fn each_row_of_the_row_menu(cx: &mut TestAppContext) {
    let rows = |table: &editor_model::Table| table.rows().iter().map(|r| r.0).collect::<Vec<_>>();
    let (_, t) = row_menu(cx, 1, "Insert above");
    assert_eq!((t.rows().len(), t.rows()[2]), (4, row(1)));
    let (_, t) = row_menu(cx, 1, "Insert below");
    assert_eq!((t.rows().len(), t.rows()[1]), (4, row(1)));
    let (_, t) = row_menu(cx, 1, "Move up");
    assert_eq!(rows(&t), vec![row(1).0, row(0).0, row(2).0]);
    let (_, t) = row_menu(cx, 1, "Move down");
    assert_eq!(rows(&t), vec![row(0).0, row(2).0, row(1).0]);
    let (_, t) = row_menu(cx, 1, "Duplicate");
    let copy = t.rows()[2];
    assert_eq!(t.rows().len(), 4);
    assert_eq!(t.cell(CellKey::new(copy, col(1))).map(|c| c.text().to_owned()), Some("1.1".into()));
    let (_, t) = row_menu(cx, 1, "Clear");
    assert!(t.cell(key(1, 0)).is_none() && t.cell(key(1, 1)).is_none());
    assert!(t.cell(key(0, 0)).is_some() && t.cell(key(2, 1)).is_some());
    let (_, t) = row_menu(cx, 1, "Delete");
    assert_eq!(rows(&t), vec![row(0).0, row(2).0]);
}

/// As [`row_menu`], for the column menu of column `c` of three columns.
fn column_menu(
    cx: &mut TestAppContext,
    c: u128,
    title: &str,
) -> (Vec<String>, editor_model::Table) {
    let (view, cx) = show(cx, || EditorState::over(store_with(2, 3, false)));
    let before = table_of(&view, cx);
    caret(&view, cx, 0, c);
    press(&view, cx, TableChrome::ColumnGrip(col(c)), false);
    let shown = rows_of_menu(&view, cx);
    choose(&view, cx, title);
    let after = table_of(&view, cx);
    undo(&view, cx);
    assert_eq!(table_of(&view, cx), before, "{title}: one undo step");
    (shown, after)
}

#[ui::test]
fn each_row_of_the_column_menu(cx: &mut TestAppContext) {
    let columns = |t: &editor_model::Table| t.columns().iter().map(|c| c.id.0).collect::<Vec<_>>();
    let (shown, t) = column_menu(cx, 1, "Insert left");
    assert_eq!(shown.len(), editor_gpui::COLUMN_MENU.len());
    assert_eq!((t.columns().len(), t.columns()[2].id), (4, col(1)));
    let (_, t) = column_menu(cx, 1, "Insert right");
    assert_eq!((t.columns().len(), t.columns()[1].id), (4, col(1)));
    let (_, t) = column_menu(cx, 1, "Move left");
    assert_eq!(columns(&t), vec![col(1).0, col(0).0, col(2).0]);
    let (_, t) = column_menu(cx, 1, "Move right");
    assert_eq!(columns(&t), vec![col(0).0, col(2).0, col(1).0]);
    let (_, t) = column_menu(cx, 1, "Align left");
    assert_eq!(t.column(col(1)).unwrap().align, Some(Align::Left));
    let (_, t) = column_menu(cx, 1, "Center");
    assert_eq!(t.column(col(1)).unwrap().align, Some(Align::Center));
    let (_, t) = column_menu(cx, 1, "Align right");
    assert_eq!(t.column(col(1)).unwrap().align, Some(Align::Right));
    let (_, t) = column_menu(cx, 1, "Duplicate");
    let copy = t.columns()[2].id;
    assert_eq!(t.cell(CellKey::new(row(1), copy)).map(|c| c.text().to_owned()), Some("1.1".into()));
    let (_, t) = column_menu(cx, 1, "Clear");
    assert!(t.cell(key(0, 1)).is_none() && t.cell(key(1, 1)).is_none());
    assert!(t.cell(key(0, 0)).is_some());
    let (_, t) = column_menu(cx, 1, "Delete");
    assert_eq!(columns(&t), vec![col(0).0, col(2).0]);
}

#[ui::test]
fn the_column_menu_checks_the_columns_alignment(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(2, 3, false)));
    let checked = |cx: &mut VisualTestContext| {
        view.read_with(cx, |view, cx| {
            let state = view.state().read(cx);
            let items = state.block_menu().and_then(|menu| menu.items.clone()).unwrap_or_default();
            items
                .iter()
                .filter(|item| item.checked)
                .map(|item| item.title.to_string())
                .collect::<Vec<_>>()
        })
    };
    caret(&view, cx, 0, 2);
    press(&view, cx, TableChrome::ColumnGrip(col(2)), false);
    assert_eq!(checked(cx), vec!["Align left"], "no alignment reads as left");
    choose(&view, cx, "Center");
    caret(&view, cx, 0, 2);
    press(&view, cx, TableChrome::ColumnGrip(col(2)), false);
    assert_eq!(checked(cx), vec!["Center"]);
}

#[ui::test]
fn the_tables_block_menu_has_its_header_switches(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(2, 2, true)));
    let at = ui::point(Pixels::from(10.), Pixels::from(10.));
    edit(&view, cx, |s, cx| s.open_block_menu(TABLE, at, cx));
    let shown = rows_of_menu(&view, cx);
    assert_eq!(&shown[..2], ["Header row", "Header column"]);
    assert!(!shown.iter().any(|title| title.starts_with("Turn") || title == "Paragraph"));
    assert!(
        shown.ends_with(&["Duplicate".into(), "Copy link".into(), "Delete".into()]),
        "{shown:?}"
    );
    let prop = |cx: &mut VisualTestContext, name| {
        view.read_with(cx, |view, cx| {
            let doc = view.state().read(cx).snapshot();
            doc.get(TABLE).and_then(|block| block.props.get(name)).and_then(|v| v.as_bool())
        })
    };
    choose(&view, cx, "Header row");
    assert_eq!(prop(cx, editor_blocks::table::HEADER_ROW), Some(false));
    edit(&view, cx, |s, cx| s.open_block_menu(TABLE, at, cx));
    choose(&view, cx, "Header column");
    assert_eq!(prop(cx, editor_blocks::table::HEADER_COLUMN), Some(true));
    undo(&view, cx);
    assert_ne!(prop(cx, editor_blocks::table::HEADER_COLUMN), Some(true), "one step");
    undo(&view, cx);
    assert_eq!(prop(cx, editor_blocks::table::HEADER_ROW), Some(true));
}

#[ui::test]
fn a_read_only_editor_shows_no_grips_bars_or_menus(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 3, false)));
    edit(&view, cx, |s, cx| s.set_preset(Preset::ReadOnly, cx));
    caret(&view, cx, 1, 1);
    let cell = view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(1, 1))).unwrap();
    hover(cx, cell.center());
    for piece in
        [TableChrome::RowGrip(row(1)), TableChrome::ColumnGrip(col(1)), TableChrome::AddRow]
    {
        assert!(chrome(&view, cx, piece).is_none(), "{piece:?}");
    }
    edit(&view, cx, |s, cx| {
        s.open_table_menu(TABLE, editor_gpui::TableLines::Rows, cell.center(), cx)
    });
    assert!(view.read_with(cx, |view, cx| view.state().read(cx).block_menu().is_none()));
}

#[ui::test]
fn a_table_past_a_limit_says_so_over_its_first_row(cx: &mut TestAppContext) {
    let make = || {
        let full = store_with(3, 2, false);
        let bytes = full.export_snapshot().unwrap();
        let limits = editor_model::Limits { table_rows: 2, ..editor_model::Limits::DEFAULT };
        let registry = full.snapshot().registry().clone();
        let mut store = editor_store::Store::open_with_limits(registry, 2, &bytes, limits).unwrap();
        store.read_all();
        EditorState::over(store)
    };
    let (view, cx) = show(cx, make);
    assert!(table_of(&view, cx).flag().is_some(), "the table is flagged");
    let cell = |cx: &mut VisualTestContext, r| {
        view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(r, 0))).unwrap()
    };
    let (first, second) = (cell(cx, 0), cell(cx, 1));
    let table = view.read_with(cx, |view, _| view.row_bounds(TABLE)).unwrap();
    let between = second.top() - first.bottom();
    let line = cx.update(|window, _| window.line_height());
    assert!(first.top() - table.top() > between + line / 2., "a note over the first row");
}

#[ui::test]
fn a_drag_that_ends_over_a_grip_opens_no_menu(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 3, false)));
    caret(&view, cx, 1, 1);
    let grip = chrome(&view, cx, TableChrome::RowGrip(row(1))).expect("drawn").center();
    let from = view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(1, 2))).unwrap().center();
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    settle(cx);
    cx.simulate_mouse_move(grip, Some(MouseButton::Left), Modifiers::none());
    settle(cx);
    cx.simulate_mouse_up(grip, MouseButton::Left, Modifiers::none());
    settle(cx);
    assert!(view.read_with(cx, |view, cx| view.state().read(cx).block_menu().is_none()));
    // A press and a release on the grip still opens it.
    caret(&view, cx, 1, 1);
    press(&view, cx, TableChrome::RowGrip(row(1)), false);
    assert!(view.read_with(cx, |view, cx| view.state().read(cx).block_menu().is_some()));
}

#[ui::test]
fn a_compact_editor_shows_no_grips_bars_or_menus(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 3, false)));
    edit(&view, cx, |s, cx| s.set_preset(Preset::Compact, cx));
    caret(&view, cx, 1, 1);
    let cell = view.read_with(cx, |view, _| view.cell_bounds(TABLE, key(1, 1))).unwrap();
    hover(cx, cell.center());
    for piece in [
        TableChrome::RowGrip(row(1)),
        TableChrome::ColumnGrip(col(1)),
        TableChrome::AddRow,
        TableChrome::AddColumn,
    ] {
        assert!(chrome(&view, cx, piece).is_none(), "{piece:?}");
    }
    let lines = editor_gpui::TableLines::Columns;
    edit(&view, cx, |s, cx| s.open_table_menu(TABLE, lines, cell.center(), cx));
    assert!(view.read_with(cx, |view, cx| view.state().read(cx).block_menu().is_none()));
}
