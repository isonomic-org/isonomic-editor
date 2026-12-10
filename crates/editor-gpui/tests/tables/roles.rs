// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a drawn table tells assistive technology (B38): a table per
//! row of the index, a row in each, and a cell, column header or row
//! header per cell, named by its text.

use editor_gpui::EditorState;
use editor_model::{Op, PropValue};
use ui::base::test_support::{ElementSnapshot, snapshots};
use ui::{Role, TestAppContext, VisualTestContext};

use crate::common::settle;
use crate::support::*;

fn drawn(cx: &mut VisualTestContext) -> Vec<ElementSnapshot> {
    cx.update(|window, _| snapshots(window))
}

/// The names of the elements of `role`, top to bottom, left to right.
fn named(cx: &mut VisualTestContext, role: Role) -> Vec<String> {
    let mut found: Vec<ElementSnapshot> =
        drawn(cx).into_iter().filter(|seen| seen.role() == Some(role)).collect();
    found.sort_by(|a, b| {
        let (a, b) = (a.bounds().origin, b.bounds().origin);
        (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap()
    });
    found.iter().map(|seen| seen.label().unwrap_or("").to_owned()).collect()
}

#[ui::test]
fn a_table_is_rows_of_cells_with_header_cells_named_as_such(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(3, 2, true)));
    assert_eq!(named(cx, Role::Table).len(), 3, "one per row of the index");
    assert_eq!(named(cx, Role::Row).len(), 3);
    assert_eq!(named(cx, Role::ColumnHeader), ["0.0", "0.1"]);
    assert_eq!(named(cx, Role::Cell), ["1.0", "1.1", "2.0", "2.1"]);
    assert!(named(cx, Role::RowHeader).is_empty());
    // With the header column on too, the first cell of each other row is
    // a row header; the first row's cells stay column headers.
    let switch = Op::SetProp {
        id: TABLE,
        key: editor_blocks::table::HEADER_COLUMN.into(),
        value: Some(PropValue::Bool(true)),
    };
    view.update(cx, |view, cx| {
        view.state().update(cx, |s, cx| assert!(s.apply(tx(vec![switch]), cx)))
    });
    settle(cx);
    assert_eq!(named(cx, Role::ColumnHeader), ["0.0", "0.1"]);
    assert_eq!(named(cx, Role::RowHeader), ["1.0", "2.0"]);
    assert_eq!(named(cx, Role::Cell), ["1.1", "2.1"]);
}

#[ui::test]
fn a_cells_name_follows_its_text(cx: &mut TestAppContext) {
    let (view, cx) = show(cx, || EditorState::over(store_with(2, 2, false)));
    edit(&view, cx, |s, cx| s.select(editor_model::Selection::cell_caret(TABLE, key(1, 1), 3), cx));
    edit(&view, cx, |s, cx| s.insert_text("5", cx));
    assert_eq!(named(cx, Role::Cell), ["0.0", "0.1", "1.0", "1.15"]);
}

#[ui::test]
fn rows_drawn_from_saved_bytes_name_their_cells(cx: &mut TestAppContext) {
    let bytes = store_with(2_000, 2, false).export_snapshot().unwrap();
    let (_view, cx) = show_held(cx, move || EditorState::open(&bytes, 2).unwrap());
    let names = named(cx, Role::Cell);
    assert!(!names.is_empty());
    assert!(names.iter().all(|name| !name.is_empty()), "the rows drawn are read first");
}
