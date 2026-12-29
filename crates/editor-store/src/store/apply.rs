// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A transaction in two steps: staged on a copy of the snapshot, where
//! the model can still refuse it, then written to the replicated
//! document.

use std::collections::HashMap;
use std::ops::Range;

use editor_model::{
    ATOM_CHAR, BlockId, CellKey, Changes, ColumnId, Content, Document, InlineText, ModelError, Op,
    RowId, TableRead,
};

use super::tally::Tally;
use super::{NORMALIZE_PASSES, Store};
use crate::error::{StoreError, replication};
use crate::read;
use crate::tables;
use crate::write;
use loro::{TreeID, TreeParentId};

/// The stretch of a block's text that `op` wrote, given `cover`, the
/// stretch earlier operations of the same transaction wrote there,
/// moved to where the text is after `op`.
fn cover(cover: Option<Range<usize>>, op: &Op) -> Option<Range<usize>> {
    let (span, moved) = match op {
        Op::ReplaceText { range, with, .. } => {
            let len = with.len();
            // A place inside the replaced range goes to its start, or
            // for the end of the stretch to the end of what replaced it.
            let moved = |at: usize, inside: usize| {
                if at <= range.start {
                    at
                } else if at >= range.end {
                    at - (range.end - range.start) + len
                } else {
                    inside
                }
            };
            let old = cover
                .map(|cover| moved(cover.start, range.start)..moved(cover.end, range.start + len));
            (range.start..range.start + len, old)
        }
        Op::AddMark { range, .. } | Op::RemoveMark { range, .. } => (range.clone(), cover),
        _ => return cover,
    };
    Some(match moved {
        Some(old) => old.start.min(span.start)..old.end.max(span.end),
        None => span,
    })
}

/// One operation the model accepted, with what writing it needs.
struct Step {
    op: Op,
    /// The blocks a removal takes with it.
    doomed: Vec<BlockId>,
    /// The text a new block starts with, or keeps after its type
    /// changed.
    kept: Option<InlineText>,
    /// The block is a table, whose objects an insertion makes.
    table: bool,
}

/// A transaction and its repairs, accepted by the model and not yet
/// written.
pub(super) struct Staged {
    draft: Document,
    steps: Vec<Step>,
    changes: Tally,
    /// The paragraphs the repairs added at the end of the document.
    pub filled: Vec<BlockId>,
}

impl Staged {
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// The operations staged, in order.
    pub fn ops(&self) -> impl Iterator<Item = &Op> {
        self.steps.iter().map(|step| &step.op)
    }

    pub fn into_changes(self) -> Changes {
        self.changes.into_changes()
    }

    fn push(&mut self, op: &Op) -> Result<(), StoreError> {
        let doomed = match op {
            Op::RemoveBlock { id } if self.draft.contains(*id) => self.draft.subtree(*id),
            _ => Vec::new(),
        };
        self.draft.apply(op)?;
        self.record(op, doomed);
        Ok(())
    }

    /// As `push` for each of `ops`, with blocks inserted one after
    /// another put in together, in time in proportion to how many
    /// there are.
    fn push_all(&mut self, ops: &[Op]) -> Result<(), StoreError> {
        let mut rest = ops;
        while let Some(first) = rest.first() {
            let run = rest.iter().take_while(|op| matches!(op, Op::InsertBlock { .. })).count();
            if run < 2 {
                self.push(first)?;
                rest = &rest[1..];
                continue;
            }
            let (inserts, after) = rest.split_at(run);
            let done = self.draft.apply_all(inserts);
            let applied = done.as_ref().err().map_or(run, |(at, _)| *at);
            for op in &inserts[..applied] {
                self.record(op, Vec::new());
            }
            done.map_err(|(_, error)| error)?;
            rest = after;
        }
        Ok(())
    }

    /// Notes `op`, applied to the draft, among the steps.
    fn record(&mut self, op: &Op, doomed: Vec<BlockId>) {
        let content = self.draft.get(op.target()).map(|block| &block.content);
        let table = matches!(content, Some(Content::Table(_)));
        let (op, kept) = match (op, content) {
            (Op::InsertBlock { .. } | Op::SetKind { .. }, Some(content)) => {
                (op.clone(), Some(content.to_inline()))
            }
            // Plain text holds no atoms.
            (Op::ReplaceText { id, range, with }, Some(Content::Plain(_))) => {
                let text: String = with.text().chars().filter(|ch| *ch != ATOM_CHAR).collect();
                let with = InlineText::plain(&text);
                (Op::ReplaceText { id: *id, range: range.clone(), with }, None)
            }
            _ => (op.clone(), None),
        };
        self.changes.record(&op);
        self.steps.push(Step { op, doomed, kept, table });
    }
}

impl Store {
    /// Runs `ops`, then the repairs the result calls for, on a copy of
    /// the snapshot. `changes` is what has changed already. Nothing of
    /// the store changes, whatever the outcome, except that block IDs
    /// the repairs drew are spent.
    ///
    /// The normalizer is shown `also` as changed too, without its being
    /// reported: what earlier imports changed when their repairs were
    /// refused.
    pub(super) fn stage(
        &mut self,
        ops: &[Op],
        changes: Changes,
        also: &Changes,
    ) -> Result<Staged, StoreError> {
        let changes = Tally::from(changes);
        let mut staged =
            Staged { draft: self.snapshot.clone(), steps: Vec::new(), changes, filled: Vec::new() };
        staged.push_all(ops)?;
        let Some(mut normalizer) = self.normalizer.take() else {
            return Ok(staged);
        };
        let mut result = Ok(());
        'passes: for _ in 0..NORMALIZE_PASSES {
            let repairs = if also.is_empty() {
                normalizer(&staged.draft, staged.changes.changes(), &mut self.ids)
            } else {
                let mut seen = Tally::from(also.clone());
                seen.merge(staged.changes.changes().clone());
                normalizer(&staged.draft, seen.changes(), &mut self.ids)
            };
            if repairs.is_empty() {
                break;
            }
            for op in &repairs {
                if let Op::InsertBlock { parent: None, index, block } = op
                    && *index == staged.draft.root().len()
                {
                    staged.filled.push(block.id);
                }
                result = staged.push(op);
                if result.is_err() {
                    break 'passes;
                }
            }
        }
        self.normalizer = Some(normalizer);
        result.map(|()| staged)
    }

    /// `op` with its index turned into a place in the replicated tree,
    /// when the tree holds nodes the snapshot left out: the block goes
    /// before the block it is put before in the snapshot, or after the
    /// last one. `None` for an operation that names no place.
    fn placed(&self, op: &Op) -> Option<Op> {
        let (parent, index, moving) = match op {
            Op::InsertBlock { parent, index, .. } => (*parent, *index, None),
            Op::MoveBlock { id, parent, index } => {
                (*parent, *index, Some(self.handles.get(id)?.node))
            }
            _ => return None,
        };
        let under = match parent {
            Some(id) => TreeParentId::Node(self.handles.get(&id)?.node),
            None => TreeParentId::Root,
        };
        let all: Vec<TreeID> = self
            .tree
            .children(under)
            .unwrap_or_default()
            .into_iter()
            .filter(|node| Some(*node) != moving)
            .collect();
        let known: Vec<usize> =
            (0..all.len()).filter(|at| self.by_node.contains_key(&all[*at])).collect();
        let at = match known.get(index) {
            Some(at) => *at,
            None => known.last().map_or(all.len(), |at| at + 1),
        };
        let mut op = op.clone();
        if let Op::InsertBlock { index, .. } | Op::MoveBlock { index, .. } = &mut op {
            *index = at;
        }
        Some(op)
    }

    /// Writes what was staged and makes it the snapshot. On an error
    /// the replicated document holds part of it and the snapshot none;
    /// the caller puts the two back in line.
    pub(super) fn write(&mut self, staged: Staged) -> Result<Changes, StoreError> {
        let Staged { draft, steps, changes, .. } = staged;
        // Per block, the one stretch its text edits wrote, in the
        // order the blocks were first edited.
        let mut texts: Vec<BlockId> = Vec::new();
        let mut spans: HashMap<BlockId, Range<usize>> = HashMap::new();
        let mut cells: Vec<(BlockId, CellKey)> = Vec::new();
        let mut inserted: Vec<(BlockId, Option<RowId>, Option<ColumnId>)> = Vec::new();
        // The tables whose rows or columns this transaction changed.
        let mut listed: Vec<BlockId> = Vec::new();
        for Step { op, doomed, kept, table } in steps {
            // The write drops the removed block's own objects.
            for gone in &doomed {
                if let Some(block) = self.handles.get(gone) {
                    self.by_node.remove(&block.node);
                }
            }
            let placed = if self.exact { None } else { self.placed(&op) };
            if !self.exact
                && matches!(
                    op,
                    Op::InsertBlock { .. } | Op::RemoveBlock { .. } | Op::MoveBlock { .. }
                )
            {
                // The snapshot's shape changed: a node left out for the
                // limit on blocks or depth may now fit, so an edit to it
                // calls for a full read again.
                self.shut.clear();
            }
            let op_here = placed.as_ref().unwrap_or(&op);
            write::apply(&self.tree, &mut self.handles, op_here, kept, table)
                .map_err(replication)?;
            for gone in doomed {
                self.handles.remove(&gone);
            }
            let id = op.target();
            if op.changes_lists() && !listed.contains(&id) {
                listed.push(id);
            }
            match op {
                Op::InsertBlock { .. } => {
                    if let Some(block) = self.handles.get(&id) {
                        self.by_node.insert(block.node, id);
                    }
                }
                // A row or column that comes into a table may have
                // cells in the replica already, under its ID.
                Op::InsertRow { row, .. } => inserted.push((id, Some(row), None)),
                Op::InsertColumn { column, .. } => inserted.push((id, None, Some(column.id))),
                _ if op.cell().is_some() => {
                    if let Some(cell) = op.cell() {
                        cells.push((id, cell));
                    }
                }
                Op::ReplaceText { .. } | Op::AddMark { .. } | Op::RemoveMark { .. } => {
                    let old = spans.remove(&id);
                    if old.is_none() {
                        texts.push(id);
                    }
                    if let Some(span) = cover(old, &op) {
                        spans.insert(id, span);
                    }
                }
                _ => {}
            }
        }
        self.snapshot = draft;
        for (id, row, column) in inserted {
            let Some(table) = self.snapshot.get(id).and_then(|block| block.content.table()) else {
                continue;
            };
            let unread = self.census.unread.get_mut(&id);
            let keys: Vec<CellKey> = match (row, column) {
                (Some(row), _) if table.has_row(row) => {
                    // The row is read whole here.
                    if let Some(unread) = unread {
                        unread.forget(row);
                    }
                    table.columns().iter().map(|column| CellKey::new(row, column.id)).collect()
                }
                (_, Some(column)) if table.column(column).is_some() => {
                    // Rows not read yet are left for their own read.
                    let read = |row: &&RowId| unread.as_ref().is_none_or(|u| !u.has(**row));
                    table.rows().iter().filter(read).map(|row| CellKey::new(*row, column)).collect()
                }
                _ => continue,
            };
            cells.extend(keys.into_iter().map(|key| (id, key)));
        }
        let mut seen = std::collections::HashSet::new();
        cells.retain(|cell| seen.insert(*cell));
        // The cells' marks are the replica's, as a block's text's are.
        let mut tables_read: Vec<BlockId> = cells.iter().map(|(id, _)| *id).collect();
        tables_read.dedup();
        for id in tables_read {
            let Some(handles) = self.handles.get(&id) else { continue };
            let keys = cells.iter().filter(|(at, _)| *at == id).map(|(_, key)| *key);
            let read = TableRead {
                cells: tables::read::cells(&handles.meta, keys, &self.limits),
                ..TableRead::default()
            };
            if self.snapshot.get(id).is_some_and(|block| block.content.table().is_some()) {
                self.take_table(id, read).ok_or(ModelError::NotTable(id))?;
            }
        }
        self.touched.extend(cells);
        for id in listed {
            self.lists_again(id);
        }
        // The replicated text decides which marks an edit ends up
        // with; where it differs from the model's answer, it wins. Only
        // the stretch the edits wrote can differ, so only that is read.
        for id in texts {
            let (Some(span), Some(handles), Some(block)) =
                (spans.remove(&id), self.handles.get(&id), self.snapshot.get(id))
            else {
                continue;
            };
            if !block.content.has_text() {
                continue;
            }
            let len = block.content.len();
            let span = span.start.min(len)..span.end.min(len);
            let text = match read::patched(&block.content, &handles.text, span) {
                Ok(text) => text,
                // Read it all when the stretch cannot be read alone.
                Err(_) => Some(read::text_of(&handles.text))
                    .filter(|stored| *stored != block.content.to_inline()),
            };
            if let Some(text) = text {
                self.snapshot.set_text(id, text)?;
            }
        }
        let mut changes = changes;
        for id in self.settle_cells(changes.changes(), false) {
            changes.changed(id);
        }
        Ok(changes.into_changes())
    }
}

#[cfg(test)]
mod tests {
    use editor_model::{BlockId, InlineText, Mark, Op};

    use super::cover;

    fn replace(range: std::ops::Range<usize>, with: &str) -> Op {
        Op::ReplaceText { id: BlockId(1), range, with: InlineText::plain(with) }
    }

    #[test]
    fn the_stretch_covers_every_edit_where_the_text_ends_up() {
        let span = cover(None, &replace(2..4, "XY"));
        assert_eq!(span, Some(2..4));
        let mark = Op::AddMark { id: BlockId(1), range: 0..1, mark: Mark::Bold };
        let span = cover(span, &mark);
        assert_eq!(span, Some(0..4));
        // A deletion after the stretch widens it to where it was; an
        // insertion inside it moves its end.
        let span = cover(span, &replace(6..9, ""));
        assert_eq!(span, Some(0..6));
        let span = cover(span, &replace(1..1, "Z"));
        assert_eq!(span, Some(0..7));
        // A deletion over the end of the stretch ends it where the
        // deletion was.
        assert_eq!(cover(Some(2..6), &replace(4..8, "")), Some(2..4));
        assert_eq!(cover(Some(2..6), &replace(0..3, "ab")), Some(0..5));
    }
}
