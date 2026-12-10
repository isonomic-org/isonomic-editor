// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The table's commands (B39) as pure functions to transactions: a
//! table inserted, rows and columns inserted, removed, moved and
//! duplicated, cells cleared, column settings set. Each is one
//! transaction, so one undo step, and `None`, changing nothing, when
//! the table is not there, an ID is not in it or a limit would be
//! passed. Rows and columns are handled alike, as lines along an axis;
//! IDs are their 128 bits.

use editor_model::{
    Align, BlockDraft, BlockId, BlockKind, CellKey, Column, ColumnId, ColumnSetting, ContentKind,
    Document, IdSource, Intent, Op, PropValue, Props, RowId, Selection, Table, TableDraft,
    Transaction, kinds,
};

use crate::build::{Builder, content, targets};
use crate::cell::{clear_op, table_of};
use crate::table_select::keep_selection;

/// The type name of the table block.
pub const TABLE: &str = kinds::TABLE;

/// Rows or columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    Rows,
    Columns,
}

/// Which side of a row or column new ones go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Before,
    After,
}

/// Where moved rows or columns go: to an index among the others, or
/// one place up or down (`-1`, `1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MoveTo {
    Index(usize),
    By(i64),
}

/// The IDs of a table's rows or columns, in order.
pub(crate) fn lines(table: &Table, axis: Axis) -> Vec<u128> {
    match axis {
        Axis::Rows => table.rows().iter().map(|row| row.0).collect(),
        Axis::Columns => table.columns().iter().map(|column| column.id.0).collect(),
    }
}

fn key(axis: Axis, line: u128, other: u128) -> CellKey {
    match axis {
        Axis::Rows => CellKey::new(RowId(line), ColumnId(other)),
        Axis::Columns => CellKey::new(RowId(other), ColumnId(line)),
    }
}

fn other(axis: Axis) -> Axis {
    match axis {
        Axis::Rows => Axis::Columns,
        Axis::Columns => Axis::Rows,
    }
}

fn most(doc: &Document, axis: Axis) -> usize {
    match axis {
        Axis::Rows => doc.limits().table_rows,
        Axis::Columns => doc.limits().table_columns,
    }
}

fn insert_op(table: BlockId, axis: Axis, index: usize, line: u128, like: Option<&Column>) -> Op {
    match axis {
        Axis::Rows => Op::InsertRow { table, index, row: RowId(line) },
        Axis::Columns => {
            let mut column = Column::new(ColumnId(line));
            column.align = like.and_then(|like| like.align);
            Op::InsertColumn { table, index, column }
        }
    }
}

fn new_line(axis: Axis, ids: &mut dyn IdSource) -> u128 {
    match axis {
        Axis::Rows => ids.next_row().0,
        Axis::Columns => ids.next_column().0,
    }
}

/// `chosen`, each once, in table order; `None` when one is not there.
pub(crate) fn in_order(table: &Table, axis: Axis, chosen: &[u128]) -> Option<Vec<u128>> {
    let all = lines(table, axis);
    if chosen.is_empty() || chosen.iter().any(|id| !all.contains(id)) {
        return None;
    }
    Some(all.into_iter().filter(|id| chosen.contains(id)).collect())
}

/// The transaction the built operations make, with a selection in the
/// table carried over to what the table has become. Any other
/// selection is left to the view, which has it already.
fn finish(doc: &Document, build: Builder, selection: &Selection) -> Option<Transaction> {
    if build.ops.is_empty() {
        return None;
    }
    let mut tx = Transaction::new(Intent::Command);
    if selection.table().is_some() {
        tx.selection = keep_selection(doc, &build.doc, selection);
    }
    tx.ops = build.ops;
    Some(tx)
}

/// Where the caret goes when a table leaves: the start of the block
/// after it, else the end of the block before, when they have text.
pub(crate) fn beside(doc: &Document, table: BlockId) -> Option<Selection> {
    if let Some(next) = doc.next_in_order(table).filter(|id| doc.edits_text(*id)) {
        return Some(Selection::caret(next, 0));
    }
    let prev = doc.prev_in_order(table).filter(|id| doc.edits_text(*id))?;
    Some(Selection::caret(prev, content(doc, prev).map_or(0, |c| c.len())))
}

/// Inserts a table of `rows` by `columns` after the block of the
/// selection (or `at`), or in place of it when it is an empty
/// paragraph, with the caret in its first cell. `None` when this
/// document has no table type, either count is 0 or past its limit,
/// or the table may not go there.
#[allow(clippy::too_many_arguments)]
pub fn table_insert(
    doc: &Document,
    selection: &Selection,
    at: Option<BlockId>,
    rows: usize,
    columns: usize,
    header_row: bool,
    ids: &mut dyn IdSource,
) -> Option<Transaction> {
    let after = at.or_else(|| match selection {
        Selection::Text { head, .. } => Some(head.block),
        Selection::Blocks(_) => targets(doc, selection).last().copied(),
        _ => selection.table(),
    });
    let after = after.filter(|id| doc.contains(*id)).or_else(|| doc.root().last().copied());
    let replace = after.and_then(|id| doc.get(id)).is_some_and(|block| {
        block.kind.is(kinds::PARAGRAPH) && block.content.is_empty() && block.children.is_empty()
    });
    let mut props = Props::new();
    let default = doc.registry().default_prop(&BlockKind::new(TABLE), "header_row");
    if default.is_some_and(|default| *default != PropValue::Bool(header_row)) {
        props.insert("header_row".to_owned(), PropValue::Bool(header_row));
    }
    let mut build = Builder::new(doc);
    let caret = place_table(&mut build, after, replace, (rows, columns), &props, ids)?;
    let mut tx = Transaction::new(Intent::Command).select(caret);
    tx.ops = build.ops;
    Some(tx)
}

/// Puts a new table of `size` (rows, columns) with `props` after block
/// `after`, or in its place when `replace`, or first in the document
/// when there is no block, and gives the caret in its first cell. The
/// table and its first rows, columns and cells are made in one
/// operation. `None` when the document has no table type, either count
/// is 0 or past its limit, or the table may not go there.
pub(crate) fn place_table(
    build: &mut Builder,
    after: Option<BlockId>,
    replace: bool,
    (rows, columns): (usize, usize),
    props: &Props,
    ids: &mut dyn IdSource,
) -> Option<Selection> {
    let kind = BlockKind::new(TABLE);
    let registry = build.doc.registry();
    if !registry.is_known(&kind) || registry.content(&kind) != ContentKind::Table {
        return None;
    }
    let limits = build.doc.limits();
    if !(1..=limits.table_rows).contains(&rows) || !(1..=limits.table_columns).contains(&columns) {
        return None;
    }
    let (parent, index) = match after {
        Some(id) => {
            let parent = build.doc.parent(id);
            let index = build.doc.index_in_parent(id)?;
            if replace {
                build.push(Op::RemoveBlock { id })?;
                (parent, index)
            } else {
                (parent, index + 1)
            }
        }
        None => (None, 0),
    };
    let id = ids.next_id();
    let rows: Vec<RowId> = (0..rows).map(|_| ids.next_row()).collect();
    let columns: Vec<Column> = (0..columns).map(|_| Column::new(ids.next_column())).collect();
    let first = CellKey::new(rows[0], columns[0].id);
    let mut block = BlockDraft::new(id, TABLE).table(TableDraft::new(rows, columns));
    block.props = props.clone();
    build.push(Op::InsertBlock { parent, index, block })?;
    build.stamp(id)?;
    Some(Selection::cell_caret(id, first, 0))
}

/// Inserts `count` empty rows or columns before or after line `at`. A
/// new column takes the alignment of `at` and no width. With no `at`,
/// which only a table with no rows (or no columns) takes, they are the
/// first.
#[allow(clippy::too_many_arguments)]
pub fn table_insert_lines(
    doc: &Document,
    selection: &Selection,
    table: BlockId,
    axis: Axis,
    at: Option<u128>,
    side: Side,
    count: usize,
    ids: &mut dyn IdSource,
) -> Option<Transaction> {
    let found = table_of(doc, table)?;
    let all = lines(found, axis);
    if count == 0 || all.len().saturating_add(count) > most(doc, axis) {
        return None;
    }
    let (index, like) = match at {
        Some(at) => {
            let place = all.iter().position(|id| *id == at)?;
            (place + usize::from(side == Side::After), found.column(ColumnId(at)).copied())
        }
        None if all.is_empty() => (0, None),
        None => return None,
    };
    let mut build = Builder::new(doc);
    for n in 0..count {
        let line = new_line(axis, ids);
        build.push(insert_op(table, axis, index + n, line, like.as_ref()))?;
    }
    finish(doc, build, selection)
}

/// Removes rows or columns. Removing every one removes the table, and
/// the caret goes beside it.
pub fn table_remove_lines(
    doc: &Document,
    selection: &Selection,
    table: BlockId,
    axis: Axis,
    chosen: &[u128],
) -> Option<Transaction> {
    let found = table_of(doc, table)?;
    let chosen = in_order(found, axis, chosen)?;
    if chosen.len() == lines(found, axis).len() {
        let mut tx = Transaction::new(Intent::Command).op(Op::RemoveBlock { id: table });
        tx.selection = beside(doc, table);
        return Some(tx);
    }
    let mut build = Builder::new(doc);
    for line in chosen {
        build.push(match axis {
            Axis::Rows => Op::RemoveRow { table, row: RowId(line) },
            Axis::Columns => Op::RemoveColumn { table, column: ColumnId(line) },
        })?;
    }
    finish(doc, build, selection)
}

/// Moves rows or columns together, in their order, to `to`: an index
/// among the lines that do not move, or one place from where the first
/// of them is. Lines that were apart end up together.
pub fn table_move_lines(
    doc: &Document,
    selection: &Selection,
    table: BlockId,
    axis: Axis,
    chosen: &[u128],
    to: MoveTo,
) -> Option<Transaction> {
    let found = table_of(doc, table)?;
    let moved = in_order(found, axis, chosen)?;
    let all = lines(found, axis);
    let rest: Vec<u128> = all.iter().copied().filter(|id| !moved.contains(id)).collect();
    let first = all.iter().position(|id| *id == moved[0])?;
    let before_first = all[..first].iter().filter(|id| !moved.contains(id)).count();
    let target = match to {
        MoveTo::Index(index) => index,
        MoveTo::By(by @ (-1 | 1)) => before_first.checked_add_signed(by as isize)?,
        MoveTo::By(_) => return None,
    };
    if target > rest.len() {
        return None;
    }
    let mut build = Builder::new(doc);
    let mut after: Option<u128> = target.checked_sub(1).map(|at| rest[at]);
    for line in moved {
        let now = table_of(&build.doc, table).map(|t| lines(t, axis))?;
        let from = now.iter().position(|id| *id == line)?;
        let without: Vec<u128> = now.iter().copied().filter(|id| *id != line).collect();
        let index = match after {
            Some(anchor) => without.iter().position(|id| *id == anchor)? + 1,
            None => 0,
        };
        if index != from {
            build.push(match axis {
                Axis::Rows => Op::MoveRow { table, row: RowId(line), index },
                Axis::Columns => Op::MoveColumn { table, column: ColumnId(line), index },
            })?;
        }
        after = Some(line);
    }
    finish(doc, build, selection)
}

/// Copies rows or columns, with their cells and a column's settings,
/// under new IDs, after the last of them.
pub fn table_duplicate_lines(
    doc: &Document,
    selection: &Selection,
    table: BlockId,
    axis: Axis,
    chosen: &[u128],
    ids: &mut dyn IdSource,
) -> Option<Transaction> {
    let found = table_of(doc, table)?;
    let chosen = in_order(found, axis, chosen)?;
    let all = lines(found, axis);
    if all.len().saturating_add(chosen.len()) > most(doc, axis) {
        return None;
    }
    let index = all.iter().position(|id| Some(id) == chosen.last())? + 1;
    let others = lines(found, other(axis));
    let mut build = Builder::new(doc);
    for (n, source) in chosen.iter().enumerate() {
        let line = new_line(axis, ids);
        let op = match (axis, found.column(ColumnId(*source))) {
            (Axis::Columns, Some(like)) => {
                let mut column = *like;
                column.id = ColumnId(line);
                Op::InsertColumn { table, index: index + n, column }
            }
            _ => insert_op(table, axis, index + n, line, None),
        };
        build.push(op)?;
        for other in &others {
            let Some(text) = found.cell(key(axis, *source, *other)) else { continue };
            let (cell, with) = (key(axis, line, *other), text.clone());
            build.push(Op::ReplaceCellText { table, cell, range: 0..0, with })?;
        }
    }
    finish(doc, build, selection)
}

/// Empties the cells where `rows` cross `columns`. Rows and columns
/// stay.
pub fn table_clear(
    doc: &Document,
    selection: &Selection,
    table: BlockId,
    rows: &[u128],
    columns: &[u128],
) -> Option<Transaction> {
    let found = table_of(doc, table)?;
    let rows = in_order(found, Axis::Rows, rows)?;
    let columns = in_order(found, Axis::Columns, columns)?;
    let mut build = Builder::new(doc);
    for row in &rows {
        for column in &columns {
            if let Some(op) = clear_op(found, table, key(Axis::Rows, *row, *column)) {
                build.push(op)?;
            }
        }
    }
    finish(doc, build, selection)
}

/// Sets a column setting on each of `columns`: `width` and `align`
/// when given, `Some(None)` clearing. A setting a column has already
/// is not written again.
pub fn table_set_column(
    doc: &Document,
    selection: &Selection,
    table: BlockId,
    columns: &[u128],
    width: Option<Option<f64>>,
    align: Option<Option<Align>>,
) -> Option<Transaction> {
    let found = table_of(doc, table)?;
    let columns = in_order(found, Axis::Columns, columns)?;
    let mut build = Builder::new(doc);
    for id in columns.into_iter().map(ColumnId) {
        let now = found.column(id)?;
        if let Some(width) = width.filter(|width| *width != now.width) {
            build.push(Op::SetColumn { table, column: id, set: ColumnSetting::Width(width) })?;
        }
        if let Some(align) = align.filter(|align| *align != now.align) {
            build.push(Op::SetColumn { table, column: id, set: ColumnSetting::Align(align) })?;
        }
    }
    finish(doc, build, selection)
}
