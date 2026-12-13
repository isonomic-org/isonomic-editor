// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Columns: blocks dragged beside a block make a list of columns, and
//! the shares of a list's width its columns take.

use editor_model::{
    BlockDraft, BlockId, Document, IdSource, Intent, Op, PropValue, Selection, Transaction, kinds,
};

use crate::build::{Builder, targets};
use crate::table::Side;

/// The key of a column's share of its list's width.
const WIDTH: &str = "width";
/// The most columns side by side in one list.
pub const MOST_COLUMNS: usize = 6;
/// The narrowest share [`set_column_widths`] gives a column.
pub const LEAST_SHARE: f64 = 0.1;

fn is(doc: &Document, id: BlockId, kind: &str) -> bool {
    doc.get(id).is_some_and(|block| block.kind.is(kind))
}

/// The column `id` is, or sits directly in.
fn column_of(doc: &Document, id: BlockId) -> Option<BlockId> {
    if is(doc, id, kinds::COLUMN) {
        return Some(id);
    }
    doc.parent(id).filter(|parent| is(doc, *parent, kinds::COLUMN))
}

/// Whether the blocks a command acts on can be put in a new column
/// beside `anchor`: none of them is the anchor, holds it, is a
/// column or holds a table (nor is the anchor a table a new list
/// would take), the list would have no more than [`MOST_COLUMNS`], and the
/// place a new list would go takes one.
pub fn can_place_beside(doc: &Document, selection: &Selection, anchor: BlockId) -> bool {
    let blocks = targets(doc, selection);
    if blocks.is_empty() || !doc.contains(anchor) {
        return false;
    }
    let inside = |id: &BlockId| *id == anchor || doc.is_ancestor(*id, anchor);
    if blocks.iter().any(|id| inside(id) || is(doc, *id, kinds::COLUMN)) {
        return false;
    }
    // A table is many rows of its own and is not put in a column.
    let table = |id: &BlockId| {
        doc.subtree(*id).iter().any(|id| doc.get(*id).is_some_and(|b| b.content.table().is_some()))
    };
    if blocks.iter().any(table) || (column_of(doc, anchor).is_none() && table(&anchor)) {
        return false;
    }
    match column_of(doc, anchor) {
        Some(column) => {
            let list = doc.parent(column);
            let count = doc.children(list).len();
            // A column of the same list the blocks empty out goes, so
            // the new one takes its place.
            let freed = doc.children(list).iter().any(|other| {
                let held = doc.children(Some(*other));
                !held.is_empty() && held.iter().all(|id| blocks.contains(id))
            });
            count < MOST_COLUMNS || freed
        }
        None => match doc.parent(anchor).and_then(|id| doc.get(id)) {
            Some(parent) => doc
                .registry()
                .allows_child(&parent.kind, &editor_model::BlockKind::new(kinds::COLUMN_LIST)),
            None => true,
        },
    }
}

/// Moves the blocks a command acts on, with what is nested in them and
/// in their order, into a new column on `side` of `anchor`, as one
/// transaction. Beside a block in a column, or beside a column, the new
/// column joins that list; beside any other block, the block and the
/// new column become a new list in its place. Columns take even shares
/// again. A column the blocks leave empty is removed, and a list left
/// with one column gives its blocks back to where it was. The blocks
/// come out selected. `None` when they cannot go there
/// ([`can_place_beside`]).
pub fn move_beside(
    doc: &Document,
    selection: &Selection,
    anchor: BlockId,
    side: Side,
    ids: &mut dyn IdSource,
) -> Option<Transaction> {
    if !can_place_beside(doc, selection, anchor) {
        return None;
    }
    let blocks = targets(doc, selection);
    let sources: Vec<BlockId> = blocks.iter().filter_map(|id| column_of(doc, *id)).collect();
    let mut build = Builder::new(doc);
    let column = ids.next_id();
    let after = |index: usize| match side {
        Side::Before => index,
        Side::After => index + 1,
    };
    let list = match column_of(doc, anchor) {
        Some(beside) => {
            let list = build.doc.parent(beside)?;
            let index = after(build.doc.index_in_parent(beside)?);
            let block = BlockDraft::new(column, kinds::COLUMN);
            build.push(Op::InsertBlock { parent: Some(list), index, block })?;
            list
        }
        None => {
            let (list, other) = (ids.next_id(), ids.next_id());
            let parent = build.doc.parent(anchor);
            let index = build.doc.index_in_parent(anchor)?;
            let block = BlockDraft::new(list, kinds::COLUMN_LIST);
            build.push(Op::InsertBlock { parent, index, block })?;
            let (first, second) = match side {
                Side::Before => (column, other),
                Side::After => (other, column),
            };
            for (index, id) in [first, second].into_iter().enumerate() {
                let block = BlockDraft::new(id, kinds::COLUMN);
                build.push(Op::InsertBlock { parent: Some(list), index, block })?;
            }
            build.push(Op::MoveBlock { id: anchor, parent: Some(other), index: 0 })?;
            list
        }
    };
    for (index, id) in blocks.iter().enumerate() {
        build.push(Op::MoveBlock { id: *id, parent: Some(column), index })?;
    }
    tidy(&mut build, &sources);
    if build.doc.contains(list) {
        even_shares(&mut build, list)?;
    }
    Some(Transaction {
        ops: build.ops,
        selection: Some(Selection::Blocks(blocks)),
        intent: Intent::Command,
    })
}

/// Clears every column's width in `list`, so each takes an even share.
fn even_shares(build: &mut Builder, list: BlockId) -> Option<()> {
    let columns = build.doc.children(Some(list)).to_vec();
    for id in columns {
        if build.doc.get(id)?.props.contains_key(WIDTH) {
            build.push(Op::SetProp { id, key: WIDTH.to_owned(), value: None })?;
        }
    }
    Some(())
}

/// Removes each of `columns` that is now empty, and gives back the
/// blocks of a list left with one column to where the list was. A list
/// left with none is removed.
pub(crate) fn tidy(build: &mut Builder, columns: &[BlockId]) {
    let mut lists: Vec<BlockId> = Vec::new();
    for column in columns {
        if !is(&build.doc, *column, kinds::COLUMN) {
            continue;
        }
        let list = build.doc.parent(*column);
        if build.doc.children(Some(*column)).is_empty()
            && build.push(Op::RemoveBlock { id: *column }).is_some()
        {
            lists.extend(list.filter(|id| !lists.contains(id)));
        }
    }
    for list in lists {
        if !is(&build.doc, list, kinds::COLUMN_LIST) {
            continue;
        }
        let left = build.doc.children(Some(list)).to_vec();
        match left[..] {
            [] => {
                let _ = build.push(Op::RemoveBlock { id: list });
            }
            [only] => {
                // The column's blocks go after the list, in order, then
                // the list goes with its column.
                let held = build.doc.children(Some(only)).to_vec();
                let mut last = list;
                for id in held {
                    if build.move_after(id, last).is_none() {
                        break;
                    }
                    last = id;
                }
                let _ = build.push(Op::RemoveBlock { id: list });
            }
            _ => {
                let _ = even_shares(build, list);
            }
        }
    }
}

/// The share of `list`'s width each of its columns takes, in order,
/// adding up to 1: a column's width, or an even share where it has
/// none, scaled to fill. Empty when `list` is not a column list.
pub fn column_shares(doc: &Document, list: BlockId) -> Vec<f64> {
    if !is(doc, list, kinds::COLUMN_LIST) {
        return Vec::new();
    }
    let columns = doc.children(Some(list));
    let even = 1.0 / columns.len().max(1) as f64;
    let shares: Vec<f64> = columns
        .iter()
        .map(|id| {
            let width = doc.get(*id).and_then(|block| match block.props.get(WIDTH) {
                Some(PropValue::Float(width)) => Some(*width),
                Some(PropValue::Int(width)) => Some(*width as f64),
                _ => None,
            });
            width.filter(|width| width.is_finite() && *width > 0.0 && *width <= 1.0).unwrap_or(even)
        })
        .collect();
    let total: f64 = shares.iter().sum();
    shares.into_iter().map(|share| share / total).collect()
}

/// Sets the shares of `list`'s width its columns take, one for each
/// column in order, as one transaction: scaled to add up to 1, with
/// none under [`LEAST_SHARE`]. `None` when `list` is not a column list,
/// the count is wrong, a share is not a positive number, or nothing
/// changes.
pub fn set_column_widths(doc: &Document, list: BlockId, shares: &[f64]) -> Option<Transaction> {
    let columns = doc.children(Some(list)).to_vec();
    let good = shares.iter().all(|share| share.is_finite() && *share > 0.0);
    if !is(doc, list, kinds::COLUMN_LIST) || columns.len() != shares.len() || !good {
        return None;
    }
    let total: f64 = shares.iter().sum();
    let least = LEAST_SHARE.min(1.0 / columns.len() as f64);
    let mut fitted: Vec<f64> = shares.iter().map(|share| (share / total).max(least)).collect();
    let total: f64 = fitted.iter().sum();
    for share in &mut fitted {
        // Rounded, so that the same drag on two machines stores the same.
        *share = (*share / total * 10_000.0).round() / 10_000.0;
    }
    let mut build = Builder::new(doc);
    for (id, share) in columns.iter().zip(fitted) {
        let value = Some(PropValue::Float(share.clamp(0.0, 1.0)));
        if doc.get(*id)?.props.get(WIDTH) != value.as_ref() {
            build.push(Op::SetProp { id: *id, key: WIDTH.to_owned(), value })?;
        }
    }
    (!build.ops.is_empty()).then_some(Transaction {
        ops: build.ops,
        selection: None,
        intent: Intent::Command,
    })
}

/// Repairs for columns `changes` touched: a column outside a column
/// list gives its blocks to where it is and goes.
pub(crate) fn stray_columns(build: &mut Builder, touched: &[BlockId]) {
    for id in touched {
        let stray = is(&build.doc, *id, kinds::COLUMN)
            && !build
                .doc
                .parent(*id)
                .is_some_and(|parent| is(&build.doc, parent, kinds::COLUMN_LIST));
        if stray && build.lift_children(*id).is_some() {
            let _ = build.push(Op::RemoveBlock { id: *id });
        }
    }
}
