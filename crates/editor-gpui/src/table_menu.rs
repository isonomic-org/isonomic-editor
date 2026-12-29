// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The row and column menus of a table, and the header switches of its
//! block menu (B39). Every row of a row or column menu is a
//! [`MenuItem`] that runs one of the table's registered commands with
//! the table as its target, on the selected rows or columns; the menu
//! is drawn, and moved through with the keys, as the block menu is.

use std::collections::BTreeMap;

use editor_model::{Align, Block, BlockId, CellKey, ColumnId, PropValue, RowId, Selection, Table};
use ui::{Context, Pixels, Point, SharedString};

use crate::block_menu::{BlockAction, BlockMenu};
use crate::extend::MenuItem;
use crate::flat::drawn_table;
use crate::state::EditorState;

/// Which lines of a table a menu acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableLines {
    Rows,
    Columns,
}

/// The rows of the row menu, in order: a title, a command and its
/// arguments.
pub const ROW_MENU: [(&str, &str, &str); 7] = [
    ("Insert above", "table_insert_rows", "side:before"),
    ("Insert below", "table_insert_rows", "side:after"),
    ("Move up", "table_move_rows", "by:-1"),
    ("Move down", "table_move_rows", "by:1"),
    ("Duplicate", "table_duplicate_rows", ""),
    ("Clear", "table_clear", "rows"),
    ("Delete", "table_remove_rows", ""),
];

/// The rows of the column menu, in order.
pub const COLUMN_MENU: [(&str, &str, &str); 10] = [
    ("Insert left", "table_insert_columns", "side:before"),
    ("Insert right", "table_insert_columns", "side:after"),
    ("Move left", "table_move_columns", "by:-1"),
    ("Move right", "table_move_columns", "by:1"),
    ("Align left", "table_set_column", "align:left"),
    ("Center", "table_set_column", "align:center"),
    ("Align right", "table_set_column", "align:right"),
    ("Duplicate", "table_duplicate_columns", ""),
    ("Clear", "table_clear", "columns"),
    ("Delete", "table_remove_columns", ""),
];

/// The titles of the header switches, first in a table's block menu.
pub const HEADER_SWITCHES: [&str; 2] = ["Header row", "Header column"];

/// The arguments a menu row names, as one map. `rows` and `columns`
/// stand for the selected ones of that kind, which `table_clear`
/// otherwise takes from both.
fn args(spec: &str, table: &Table, selection: &Selection) -> PropValue {
    let mut map = BTreeMap::new();
    let ids = |ids: Vec<u128>| PropValue::List(ids.into_iter().map(hex).collect());
    match spec.split_once(':') {
        Some(("side", side)) => {
            map.insert("side".to_owned(), PropValue::Text(side.to_owned()));
        }
        Some(("by", by)) => {
            map.insert("by".to_owned(), PropValue::Int(by.parse().unwrap_or(1)));
        }
        Some(("align", align)) => {
            map.insert("align".to_owned(), PropValue::Text(align.to_owned()));
        }
        _ => {}
    }
    if let Selection::Cells { rows, columns, .. } = selection {
        let in_order = |all: Vec<u128>, chosen: Vec<u128>| {
            all.into_iter().filter(|id| chosen.contains(id)).collect::<Vec<_>>()
        };
        let all_rows = table.rows().iter().map(|row| row.0).collect();
        let all_columns = table.columns().iter().map(|column| column.id.0).collect();
        let rows = in_order(all_rows, rows.iter().map(|row| row.0).collect());
        let columns = in_order(all_columns, columns.iter().map(|column| column.0).collect());
        match spec {
            "rows" => {
                map.insert("rows".to_owned(), ids(rows));
            }
            "columns" => {
                map.insert("columns".to_owned(), ids(columns));
            }
            _ => {}
        }
    }
    PropValue::Map(map)
}

/// An ID as a command argument: 32 hex digits.
fn hex(id: u128) -> PropValue {
    PropValue::Text(format!("{id:032x}"))
}

impl crate::view::EditorView {
    /// Select the full span like a grip press and open the menu at the head cell.
    pub(crate) fn table_menu_by_keys(&mut self, lines: TableLines, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        if state.composing().is_some() {
            return;
        }
        if state.is_read_only() || !state.preset().has_block_menu() {
            return;
        }
        let (id, anchor, head) = match state.selection() {
            Selection::CellText { table, cell, .. } => (*table, *cell, *cell),
            Selection::Cells { table, rows, columns } => {
                let (Some(&first), Some(&last)) = (rows.first(), rows.last()) else { return };
                let (Some(&left), Some(&right)) = (columns.first(), columns.last()) else { return };
                (*table, CellKey::new(first, left), CellKey::new(last, right))
            }
            _ => return,
        };
        let Some(bounds) = self.cell_bounds(id, head) else { return };
        let doc = state.snapshot();
        let Some(table) = drawn_table(&doc, id) else { return };
        let line = |cell: CellKey| match lines {
            TableLines::Rows => cell.row.0,
            TableLines::Columns => cell.column.0,
        };
        let Some(selection) = whole_lines(table, id, lines, line(anchor), line(head)) else {
            return;
        };
        self.edit(cx, |s, cx| {
            s.select(selection, cx);
            s.open_table_menu(id, lines, bounds.origin, cx);
            s.step_block_menu(true, cx);
        });
    }
}

/// The alignment a column menu row sets, when it is one.
fn align_of(spec: &str) -> Option<Align> {
    match spec {
        "align:left" => Some(Align::Left),
        "align:center" => Some(Align::Center),
        "align:right" => Some(Align::Right),
        _ => None,
    }
}

/// The selected rows or columns, every one of the other kind with them:
/// whole rows or whole columns.
pub(crate) fn whole_lines(
    table: &Table,
    id: BlockId,
    lines: TableLines,
    anchor: u128,
    head: u128,
) -> Option<Selection> {
    let rows: Vec<u128> = table.rows().iter().map(|row| row.0).collect();
    let columns: Vec<u128> = table.columns().iter().map(|column| column.id.0).collect();
    let (chosen, other) = match lines {
        TableLines::Rows => (&rows, &columns),
        TableLines::Columns => (&columns, &rows),
    };
    let span = span(chosen, anchor, head)?;
    let other = other.clone();
    Some(match lines {
        TableLines::Rows => Selection::Cells {
            table: id,
            rows: span.into_iter().map(RowId).collect(),
            columns: other.into_iter().map(ColumnId).collect(),
        },
        TableLines::Columns => Selection::Cells {
            table: id,
            rows: other.into_iter().map(RowId).collect(),
            columns: span.into_iter().map(ColumnId).collect(),
        },
    })
}

/// From `anchor` to `head` in `all`: the anchor first, the head last,
/// those between in order.
fn span(all: &[u128], anchor: u128, head: u128) -> Option<Vec<u128>> {
    let a = all.iter().position(|id| *id == anchor)?;
    let h = all.iter().position(|id| *id == head)?;
    if a == h {
        return Some(vec![anchor]);
    }
    let middle = all[a.min(h) + 1..a.max(h)].iter().copied();
    Some(std::iter::once(anchor).chain(middle).chain(std::iter::once(head)).collect())
}

/// The anchor of a selection of whole rows or columns of `table`, of
/// `lines`' kind: the first listed.
pub(crate) fn selected_anchor(
    selection: &Selection,
    table: &Table,
    id: BlockId,
    lines: TableLines,
) -> Option<u128> {
    let Selection::Cells { table: at, rows, columns } = selection else { return None };
    if *at != id {
        return None;
    }
    match lines {
        TableLines::Rows if columns.len() == table.columns().len() => rows.first().map(|r| r.0),
        TableLines::Columns if rows.len() == table.rows().len() => columns.first().map(|c| c.0),
        _ => None,
    }
}

/// Whether a header switch of a table's block menu is on.
pub(crate) fn switch_on(block: Option<&Block>, action: BlockAction) -> bool {
    let name = match action {
        BlockAction::HeaderRow => editor_blocks::table::HEADER_ROW,
        BlockAction::HeaderColumn => editor_blocks::table::HEADER_COLUMN,
        _ => return false,
    };
    let on = block.and_then(|block| block.props.get(name)).and_then(PropValue::as_bool);
    // The header row is on unless it is turned off (B32).
    on.unwrap_or(matches!(action, BlockAction::HeaderRow))
}

/// The rows a table's block menu starts with.
pub(crate) fn header_rows() -> impl Iterator<Item = (SharedString, BlockAction)> {
    let actions = [BlockAction::HeaderRow, BlockAction::HeaderColumn];
    HEADER_SWITCHES.into_iter().map(SharedString::new_static).zip(actions)
}

impl EditorState {
    /// Opens the menu of the selected rows or columns of `table` at
    /// `at`, keeping the selection.
    pub fn open_table_menu(
        &mut self,
        table: BlockId,
        lines: TableLines,
        at: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let doc = self.snapshot();
        let Some(found) = drawn_table(&doc, table) else { return };
        if !self.preset().has_block_menu() || self.is_read_only() {
            return;
        }
        let spec: &[(&str, &str, &str)] = match lines {
            TableLines::Rows => &ROW_MENU,
            TableLines::Columns => &COLUMN_MENU,
        };
        let selection = self.selection().clone();
        let current = match &selection {
            Selection::Cells { columns, .. } if columns.len() == 1 => {
                found.column(columns[0]).and_then(|column| column.align)
            }
            _ => None,
        };
        let items = spec
            .iter()
            .map(|(title, command, spec)| {
                let item = MenuItem::new(*title, *command).args(args(spec, found, &selection));
                let checked = align_of(spec).is_some_and(|align| {
                    current == Some(align) || (current.is_none() && align == Align::Left)
                });
                item.checked(checked)
            })
            .collect();
        self.menu = None;
        let menu = BlockMenu { block: table, at, selected: None, items: None, lines: Some(lines) };
        self.block_menu = Some(menu);
        self.set_block_menu_items(items);
        cx.notify();
    }
}

impl EditorState {
    /// Turns a table's header row or column over: one `SetProp`, one
    /// undo step. The selection stays the table's.
    pub(crate) fn switch_header(
        &mut self,
        table: BlockId,
        action: BlockAction,
        cx: &mut Context<Self>,
    ) -> bool {
        let doc = self.snapshot();
        let name = match action {
            BlockAction::HeaderRow => editor_blocks::table::HEADER_ROW,
            BlockAction::HeaderColumn => editor_blocks::table::HEADER_COLUMN,
            _ => return false,
        };
        let on = switch_on(doc.get(table), action);
        let tx = editor_commands::set_prop(&doc, table, name, PropValue::Bool(!on));
        self.run(tx.map(|tx| tx.select(Selection::Blocks(vec![table]))), cx)
    }
}
