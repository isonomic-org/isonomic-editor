// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Writing a transaction's operations to the snapshot and to the
//! replicated document.

use editor_model::{ATOM_CHAR, Changes, Content, InlineText, Op};
use loro::TreeID;

use super::{Store, StoreError, replication};
use crate::{read, write};

impl Store {
    pub(super) fn apply_ops(
        &mut self,
        ops: &[Op],
        changes: &mut Changes,
        dirty: &mut bool,
    ) -> Result<(), StoreError> {
        let mut applied = 0;
        let result = ops.iter().try_for_each(|op| {
            self.apply_op(op, dirty)?;
            applied += 1;
            Ok(())
        });
        changes.record_all(&ops[..applied]);
        result
    }

    fn apply_op(&mut self, op: &Op, dirty: &mut bool) -> Result<(), StoreError> {
        let doomed = match op {
            Op::RemoveBlock { id } if self.snapshot.contains(*id) => self.snapshot.subtree(*id),
            _ => Vec::new(),
        };
        let doomed_nodes: Vec<TreeID> =
            doomed.iter().filter_map(|id| self.handles.get(id)).map(|block| block.node).collect();
        self.snapshot.apply(op)?;
        let id = op.target();
        let content = self.snapshot.get(id).map(|block| &block.content);
        let plain_text = matches!(content, Some(Content::Plain(_)));
        let has_text = content.is_some_and(Content::has_text);
        // The model's text after the change is written whole only
        // for a new block or a new type; text edits leave it alone.
        let kept = match op {
            Op::InsertBlock { .. } | Op::SetKind { .. } => content.map(Content::to_inline),
            _ => None,
        };
        let plain;
        let written = match op {
            Op::ReplaceText { range, with, .. } if plain_text => {
                let text: String = with.text().chars().filter(|ch| *ch != ATOM_CHAR).collect();
                plain =
                    Op::ReplaceText { id, range: range.clone(), with: InlineText::plain(&text) };
                &plain
            }
            _ => op,
        };
        *dirty = true;
        write::apply(&self.tree, &mut self.handles, written, kept).map_err(replication)?;
        for gone in doomed {
            self.handles.remove(&gone);
        }
        for node in doomed_nodes {
            self.by_node.remove(&node);
        }
        if let (Op::InsertBlock { .. }, Some(block)) = (op, self.handles.get(&id)) {
            self.by_node.insert(block.node, id);
        }
        // Only the stretch the operation wrote can differ from the
        // model, so only that stretch is read back.
        let span = match written {
            Op::ReplaceText { range, with, .. } => Some(range.start..range.start + with.len()),
            Op::AddMark { range, .. } | Op::RemoveMark { range, .. } => Some(range.clone()),
            _ => None,
        };
        if let (Some(span), Some(handles), Some(block)) =
            (span, self.handles.get(&id), self.snapshot.get(id))
            && has_text
            && let Some(text) =
                read::patched(&block.content, &handles.text, span).map_err(replication)?
        {
            self.snapshot.set_text(id, text)?;
        }
        Ok(())
    }
}
