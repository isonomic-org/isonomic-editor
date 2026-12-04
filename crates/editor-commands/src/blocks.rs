// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Block selections: lifting a text selection to its blocks, and
//! moving or growing a block selection with the arrows.

use editor_model::{BlockId, Document, Selection};

use crate::build::targets;

/// The blocks a text selection touches, as a block selection: what
/// Escape does. A block selection, or one of cells, has nothing to lift.
pub fn lift_selection(doc: &Document, selection: &Selection) -> Option<Selection> {
    match selection {
        Selection::Text { .. } => {
            let blocks = targets(doc, selection);
            (!blocks.is_empty()).then_some(Selection::Blocks(blocks))
        }
        _ => None,
    }
}

/// Moves a block selection to the block before or after it, or with
/// `extend` grows it by that block. `order` is the blocks as drawn, top
/// to bottom, so hidden blocks are skipped; blocks inside a selected
/// one move with it and are never stepped onto. At the document's
/// edge nothing changes.
pub fn step_blocks(
    doc: &Document,
    order: &[BlockId],
    selection: &Selection,
    down: bool,
    extend: bool,
) -> Option<Selection> {
    let Selection::Blocks(_) = selection else { return None };
    let selected = targets(doc, selection);
    let inside = |id: BlockId| selected.iter().any(|s| *s == id || doc.is_ancestor(*s, id));
    let at = |id: &BlockId| order.iter().position(|o| o == id);
    let (first, last) = (at(selected.first()?)?, selected.iter().filter_map(at).max()?);
    let next = match down {
        true => order[last + 1..].iter().copied().find(|id| !inside(*id)),
        false => order[..first].iter().rev().copied().find(|id| !inside(*id)),
    }?;
    if !extend {
        return Some(Selection::Blocks(vec![next]));
    }
    let mut grown = selected;
    grown.push(next);
    let grown = targets(doc, &Selection::Blocks(grown));
    Some(Selection::Blocks(grown))
}
