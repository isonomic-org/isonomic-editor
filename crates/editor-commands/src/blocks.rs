// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Block selections: lifting a text selection to its blocks, and
//! moving or growing a block selection with the arrows.

use editor_model::{BlockId, Document, Selection};

use crate::build::targets;

/// The blocks a text selection touches, as a block selection: what
/// Escape does. It lifts one level in a table too: a cell's text to
/// that cell, selected cells to the table as a block. A block
/// selection has nothing to lift.
pub fn lift_selection(doc: &Document, selection: &Selection) -> Option<Selection> {
    match selection {
        Selection::Text { .. } => {
            let blocks = targets(doc, selection);
            (!blocks.is_empty()).then_some(Selection::Blocks(blocks))
        }
        Selection::CellText { table, cell, .. } => {
            let found = crate::cell::table_of(doc, *table)?;
            found.has_cell(*cell).then(|| Selection::cell(*table, *cell))
        }
        Selection::Cells { table, .. } => {
            doc.contains(*table).then(|| Selection::Blocks(vec![*table]))
        }
        _ => None,
    }
}

/// The two ends of a block selection made with the arrows: the block
/// it grows from, which stays, and the block it last grew to, which
/// moves. Blocks are stepped in the order drawn, so the selection is
/// every block from one to the other, with what is nested in them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockRange {
    pub anchor: BlockId,
    pub head: BlockId,
}

/// Moves a block selection to the block before or after it, or with
/// `extend` moves its head by a block, which grows the selection or,
/// back towards the anchor, shrinks it. `order` is the blocks as
/// drawn, top to bottom, so hidden blocks are skipped: a selection
/// whose first block is hidden steps from its first block drawn.
/// Blocks inside a selected one move with it and are never stepped
/// onto. `range` is the one this returned last; when it no longer
/// gives `selection`, the selection's own ends are used, the anchor
/// at the end away from the step. At the document's edge, or with no
/// selected block drawn, nothing changes.
pub fn step_blocks(
    doc: &Document,
    order: &[BlockId],
    selection: &Selection,
    range: Option<BlockRange>,
    down: bool,
    extend: bool,
) -> Option<(Selection, BlockRange)> {
    let Selection::Blocks(_) = selection else { return None };
    let selected = targets(doc, selection);
    let inside = |id: BlockId| selected.iter().any(|s| *s == id || doc.is_ancestor(*s, id));
    let at = |id: &BlockId| order.iter().position(|o| o == id);
    let shown: Vec<usize> =
        order.iter().enumerate().filter(|(_, id)| inside(**id)).map(|(at, _)| at).collect();
    let (first, last) = (*shown.first()?, *shown.last()?);
    if !extend {
        let next = match down {
            true => order[last + 1..].iter().copied().find(|id| !inside(*id)),
            false => order[..first].iter().rev().copied().find(|id| !inside(*id)),
        }?;
        return Some((Selection::Blocks(vec![next]), BlockRange { anchor: next, head: next }));
    }
    let kept = range.and_then(|r| {
        let ends = (at(&r.anchor)?, at(&r.head)?);
        (span(doc, order, ends) == selected).then_some(ends)
    });
    let (anchor, mut head) = kept.unwrap_or(if down { (first, last) } else { (last, first) });
    loop {
        head = match down {
            true => head.checked_add(1).filter(|h| *h < order.len())?,
            false => head.checked_sub(1)?,
        };
        let grown = span(doc, order, (anchor, head));
        if grown != selected {
            let range = BlockRange { anchor: order[anchor], head: order[head] };
            return Some((Selection::Blocks(grown), range));
        }
    }
}

/// The blocks drawn from one position in `order` to another, either
/// way round, as a block selection keeps them.
fn span(doc: &Document, order: &[BlockId], (a, b): (usize, usize)) -> Vec<BlockId> {
    let blocks = order[a.min(b)..=a.max(b)].to_vec();
    targets(doc, &Selection::Blocks(blocks))
}

/// The blocks drawn from `a` to `b` in `order`, either way round, as a
/// block selection: what a drag from a cell out of its table selects,
/// the table and the blocks up to the pointer (B37). `None` when either
/// is not in `order`.
pub fn blocks_between(
    doc: &Document,
    order: &[BlockId],
    a: BlockId,
    b: BlockId,
) -> Option<Selection> {
    let at = |id: BlockId| order.iter().position(|o| *o == id);
    let blocks = span(doc, order, (at(a)?, at(b)?));
    (!blocks.is_empty()).then_some(Selection::Blocks(blocks))
}
