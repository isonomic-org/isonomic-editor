// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The table's commands (B39) as [`BlockCommand`]s, run by name with
//! one map of arguments. IDs are written as 32 hex digits. A command
//! with no `rows` or `columns` argument acts on those of the selection;
//! the table is the command's target, else the selection's. Every one
//! returns `None`, changing nothing, when its target is not a table,
//! an argument does not read, an ID is not in the table, or the result
//! would pass a limit.

use std::sync::Arc;

use editor_model::{Align, BlockId, Document, PropValue, Selection};

use crate::cell::table_of;
use crate::custom::{BlockCommand, CommandCx, Edit};
use crate::table::{
    Axis, MoveTo, Side, in_order, lines, table_clear, table_duplicate_lines, table_insert,
    table_insert_lines, table_move_lines, table_remove_lines, table_set_column,
};
use crate::table_keys::{table_cell_below, table_next_cell, table_previous_cell};

/// The names of the table's commands, in the order of B39.
pub const TABLE_COMMANDS: [&str; 14] = [
    "table_insert",
    "table_insert_rows",
    "table_insert_columns",
    "table_remove_rows",
    "table_remove_columns",
    "table_move_rows",
    "table_move_columns",
    "table_duplicate_rows",
    "table_duplicate_columns",
    "table_clear",
    "table_set_column",
    "table_next_cell",
    "table_previous_cell",
    "table_cell_below",
];

/// The rows or columns past which `table_insert` makes no table: more
/// would take the default limits, not a menu row.
const MOST_INSERTED: i64 = 1000;

struct TableCommand(usize);

/// The table's commands, one for each of [`TABLE_COMMANDS`].
pub fn table_commands() -> Vec<Arc<dyn BlockCommand>> {
    (0..TABLE_COMMANDS.len())
        .map(|at| Arc::new(TableCommand(at)) as Arc<dyn BlockCommand>)
        .collect()
}

impl BlockCommand for TableCommand {
    fn name(&self) -> &str {
        TABLE_COMMANDS[self.0]
    }

    fn run(&self, cx: &mut CommandCx<'_>, args: &PropValue) -> Option<Edit> {
        let args = Args::read(args)?;
        let (doc, selection) = (cx.document(), cx.selection());
        let tx = match self.name() {
            "table_insert" => {
                let rows = args.count("rows", 3)?;
                let columns = args.count("columns", 3)?;
                let header = args.flag("header_row", true)?;
                let at = cx.target();
                table_insert(doc, selection, at, rows, columns, header, cx.ids())?
            }
            "table_next_cell" => table_next_cell(doc, &in_table(cx)?, cx.ids())?,
            "table_previous_cell" => table_previous_cell(doc, &in_table(cx)?)?,
            "table_cell_below" => table_cell_below(doc, &in_table(cx)?, cx.ids())?,
            name => {
                let table = table_id(cx)?;
                let axis = if name.ends_with("columns") { Axis::Columns } else { Axis::Rows };
                match name {
                    "table_insert_rows" | "table_insert_columns" => {
                        let side = args.side()?;
                        let empty = table_of(doc, table).is_some_and(|t| lines(t, axis).is_empty());
                        let at = match args.get("at") {
                            Some(value) => Some(id(value)?),
                            // An empty table offers to add a row and a column.
                            None if empty => None,
                            None => {
                                let chosen = chosen(doc, selection, table, axis)?;
                                Some(*if side == Side::Before {
                                    chosen.first()
                                } else {
                                    chosen.last()
                                }?)
                            }
                        };
                        let count = args.count("count", 1)?;
                        table_insert_lines(doc, selection, table, axis, at, side, count, cx.ids())?
                    }
                    "table_remove_rows" | "table_remove_columns" => {
                        let chosen = args.lines(doc, selection, table, axis)?;
                        table_remove_lines(doc, selection, table, axis, &chosen)?
                    }
                    "table_move_rows" | "table_move_columns" => {
                        let chosen = args.lines(doc, selection, table, axis)?;
                        let to = args.move_to()?;
                        table_move_lines(doc, selection, table, axis, &chosen, to)?
                    }
                    "table_duplicate_rows" | "table_duplicate_columns" => {
                        let chosen = args.lines(doc, selection, table, axis)?;
                        table_duplicate_lines(doc, selection, table, axis, &chosen, cx.ids())?
                    }
                    "table_clear" => {
                        let rows = args.lines_or_all(doc, selection, table, Axis::Rows)?;
                        let columns = args.lines_or_all(doc, selection, table, Axis::Columns)?;
                        table_clear(doc, selection, table, &rows, &columns)?
                    }
                    "table_set_column" => {
                        let columns = match args.get("column") {
                            Some(value) => vec![id(value)?],
                            None => chosen(doc, selection, table, Axis::Columns)?,
                        };
                        let width = args.width()?;
                        let align = args.align()?;
                        if width.is_none() && align.is_none() {
                            return None;
                        }
                        table_set_column(doc, selection, table, &columns, width, align)?
                    }
                    _ => return None,
                }
            }
        };
        Some(Edit::from_transaction(tx))
    }
}

/// The table the command acts on: its target when that is a table,
/// else the table of the selection, or a table selected alone.
fn table_id(cx: &CommandCx<'_>) -> Option<BlockId> {
    let doc = cx.document();
    let table = cx.target().or_else(|| match cx.selection() {
        Selection::Blocks(blocks) if blocks.len() == 1 => blocks.first().copied(),
        selection => selection.table(),
    })?;
    table_of(doc, table).map(|_| table)
}

/// The selection, when it is in the command's table.
fn in_table(cx: &CommandCx<'_>) -> Option<Selection> {
    let table = table_id(cx)?;
    let selection = cx.selection();
    (selection.table() == Some(table)).then(|| selection.clone())
}

/// The rows or columns of the selection in `table`, in table order.
fn chosen(doc: &Document, selection: &Selection, table: BlockId, axis: Axis) -> Option<Vec<u128>> {
    let found = table_of(doc, table)?;
    let ids: Vec<u128> = match (selection, axis) {
        (Selection::CellText { table: at, cell, .. }, Axis::Rows) if *at == table => {
            vec![cell.row.0]
        }
        (Selection::CellText { table: at, cell, .. }, Axis::Columns) if *at == table => {
            vec![cell.column.0]
        }
        (Selection::Cells { table: at, rows, .. }, Axis::Rows) if *at == table => {
            rows.iter().map(|row| row.0).collect()
        }
        (Selection::Cells { table: at, columns, .. }, Axis::Columns) if *at == table => {
            columns.iter().map(|column| column.0).collect()
        }
        _ => return None,
    };
    let present: Vec<u128> = ids.into_iter().filter(|id| lines(found, axis).contains(id)).collect();
    in_order(found, axis, &present)
}

/// A row or column ID in its written form: 32 hex digits.
fn id(value: &PropValue) -> Option<u128> {
    let text = value.as_text()?;
    if text.len() != 32 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u128::from_str_radix(text, 16).ok()
}

/// The arguments: a map, or nothing.
struct Args<'a>(Option<&'a std::collections::BTreeMap<String, PropValue>>);

impl<'a> Args<'a> {
    fn read(value: &'a PropValue) -> Option<Self> {
        match value {
            PropValue::Null => Some(Self(None)),
            PropValue::Map(map) => Some(Self(Some(map))),
            _ => None,
        }
    }

    fn get(&self, key: &str) -> Option<&'a PropValue> {
        self.0?.get(key)
    }

    /// A count from 1, `default` when it is not given.
    fn count(&self, key: &str, default: usize) -> Option<usize> {
        match self.get(key) {
            None => Some(default),
            Some(value) => {
                let count = value.as_int().filter(|n| (1..=MOST_INSERTED).contains(n))?;
                usize::try_from(count).ok()
            }
        }
    }

    fn flag(&self, key: &str, default: bool) -> Option<bool> {
        self.get(key).map_or(Some(default), PropValue::as_bool)
    }

    fn side(&self) -> Option<Side> {
        match self.get("side").map(PropValue::as_text) {
            None | Some(Some("after")) => Some(Side::After),
            Some(Some("before")) => Some(Side::Before),
            _ => None,
        }
    }

    fn lines(
        &self,
        doc: &Document,
        selection: &Selection,
        table: BlockId,
        axis: Axis,
    ) -> Option<Vec<u128>> {
        let key = if axis == Axis::Rows { "rows" } else { "columns" };
        match self.get(key) {
            Some(PropValue::List(items)) => items.iter().map(id).collect(),
            Some(_) => None,
            None => chosen(doc, selection, table, axis),
        }
    }

    /// As [`Args::lines`], every one when neither the arguments nor the
    /// selection name any.
    fn lines_or_all(
        &self,
        doc: &Document,
        selection: &Selection,
        table: BlockId,
        axis: Axis,
    ) -> Option<Vec<u128>> {
        let key = if axis == Axis::Rows { "rows" } else { "columns" };
        if self.get(key).is_some() {
            return self.lines(doc, selection, table, axis);
        }
        chosen(doc, selection, table, axis).or_else(|| Some(lines(table_of(doc, table)?, axis)))
    }

    fn move_to(&self) -> Option<MoveTo> {
        match (self.get("to"), self.get("by")) {
            (Some(to), None) => Some(MoveTo::Index(usize::try_from(to.as_int()?).ok()?)),
            (None, Some(by)) => Some(MoveTo::By(by.as_int().filter(|by| matches!(by, -1 | 1))?)),
            _ => None,
        }
    }

    /// The width to set: absent leaves it, null clears it.
    fn width(&self) -> Option<Option<Option<f64>>> {
        Some(match self.get("width") {
            None => None,
            Some(PropValue::Null) => Some(None),
            Some(PropValue::Float(width)) => Some(Some(*width)),
            Some(PropValue::Int(width)) => Some(Some(*width as f64)),
            Some(_) => return None,
        })
    }

    fn align(&self) -> Option<Option<Option<Align>>> {
        Some(match self.get("align") {
            None => None,
            Some(PropValue::Null) => Some(None),
            Some(value) => Some(Some(match value.as_text()? {
                "left" => Align::Left,
                "center" => Align::Center,
                "right" => Align::Right,
                _ => return None,
            })),
        })
    }
}
