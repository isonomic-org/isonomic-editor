// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the view works out for each frame besides its rows: which rows
//! the list must measure again, the head, and the highlights of the
//! selection and of the open search.

use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use editor_commands::{FoundIn, selection_ranges};
use editor_model::{BlockId, Document, Selection};
use ui::{App, Hsla};

use crate::flat::Flat;
use crate::surface::Head;
use crate::view::{ESTIMATE_ABOVE, EditorView};

impl EditorView {
    /// Tells the list which rows changed since the last frame: the
    /// rows between the longest unchanged start and end.
    pub(crate) fn list_rows(&mut self, order: &Rc<Vec<Flat>>) {
        let old = &self.listed;
        if Rc::ptr_eq(old, order) || **old == **order {
            return;
        }
        let start = old.iter().zip(order.iter()).take_while(|(a, b)| a == b).count();
        let most = old.len().min(order.len()) - start;
        let end =
            old.iter().rev().zip(order.iter().rev()).take(most).take_while(|(a, b)| a == b).count();
        let added = order.len() - start - end;
        self.list.splice(start..old.len() - end, added);
        self.tables.borrow_mut().counts.spliced += added;
        if added > ESTIMATE_ABOVE {
            // Estimate again after the next layout.
            self.estimated.take();
        }
        self.listed = order.clone();
    }

    /// Selection highlights for the frame, by leaf key.
    pub(crate) fn decorations(
        &self,
        doc: &Document,
        selection: &Selection,
        color: Hsla,
    ) -> HashMap<u64, Vec<(Range<usize>, Hsla)>> {
        let mut out: HashMap<u64, Vec<(Range<usize>, Hsla)>> = HashMap::new();
        let mut add = |id: BlockId, range: Range<usize>| {
            if range.start < range.end {
                let key = self.keys.borrow_mut().of(id);
                out.entry(key).or_default().push((range, color));
            }
        };
        match selection {
            Selection::Text { .. } => {
                for (id, range) in selection_ranges(doc, selection) {
                    add(id, range);
                }
            }
            Selection::Blocks(blocks) => {
                for id in blocks.iter().flat_map(|id| doc.subtree(*id)) {
                    let len = doc.get(id).map_or(0, |block| block.content.len());
                    add(id, 0..len);
                }
            }
            Selection::CellText { table, cell, anchor, head, .. } => {
                let range = *anchor.min(head)..*anchor.max(head);
                if range.start < range.end {
                    let key = self.keys.borrow_mut().of_cell(*table, *cell);
                    out.entry(key).or_default().push((range, color));
                }
            }
            _ => {}
        }
        out
    }
}

impl EditorView {
    /// A highlight under every match of the open search, by leaf key.
    /// The selection is drawn over the one it is on.
    pub(crate) fn found_decorations(
        &self,
        color: Hsla,
        cx: &App,
    ) -> HashMap<u64, Vec<(Range<usize>, Hsla)>> {
        let mut out: HashMap<u64, Vec<(Range<usize>, Hsla)>> = HashMap::new();
        let Some(find) = self.state.read(cx).found() else { return out };
        let mut keys = self.keys.borrow_mut();
        for (at, range) in find.matches() {
            let key = match *at {
                FoundIn::Block(id) => keys.of(id),
                FoundIn::Cell { table, cell } => keys.of_cell(table, cell),
            };
            out.entry(key).or_default().push((range.clone(), color));
        }
        out
    }
}

impl EditorView {
    /// Where the selection's moving end is this frame: its leaf, in a
    /// block's text or a cell's, its offset, and the row to bring into
    /// view when `reveal`.
    pub(crate) fn head_of(
        &self,
        selection: &Selection,
        order: &[Flat],
        reveal: bool,
    ) -> Option<Head> {
        let (key, offset, row) = match selection {
            Selection::CellText { table, cell, head, .. } => {
                let key = self.keys.borrow_mut().of_cell(*table, *cell);
                let at = |flat: &Flat| flat.block == *table && flat.row == Some(cell.row);
                (key, *head, reveal.then(|| order.iter().position(at)).flatten())
            }
            _ => {
                let head = selection.head()?;
                let key = self.keys.borrow_mut().of(head.block);
                let at = |flat: &Flat| flat.block == head.block;
                (key, head.offset, reveal.then(|| order.iter().position(at)).flatten())
            }
        };
        Some(Head {
            key,
            offset,
            row,
            caret: selection.is_caret(),
            upstream: self.upstream.as_ref() == Some(selection),
        })
    }
}
