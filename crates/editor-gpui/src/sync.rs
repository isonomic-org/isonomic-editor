// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading the store, merging other replicas' updates and applying a
//! command's transaction from outside the view.

use editor_model::{
    Affinity, BlockId, CellKey, Changes, InlineText, Position, Selection, Transaction,
    is_grapheme_boundary, prev_grapheme,
};
use editor_store::{Anchor, Store, StoreError};
use ui::Context;

use crate::state::{EditorEvent, EditorState};

impl EditorState {
    /// The store, to read: its version, and the updates another
    /// replica has not seen.
    pub fn store(&self) -> &Store {
        &self.store
    }

    /// Whether there is an undone step to redo.
    pub fn can_redo(&self) -> bool {
        self.store.can_redo()
    }

    /// Merges updates exported by another replica of this document.
    /// Merging is allowed in a read-only editor: what is read-only is
    /// this editor, not the document. A text selection follows the
    /// text it was on, as with [`EditorState::apply`]: text another
    /// replica put in before an end, or right at it, moves that end
    /// on. Sends [`EditorEvent::Merged`],
    /// also when the updates held nothing new; bytes that are not
    /// updates change nothing and give the store's error.
    pub fn merge(&mut self, updates: &[u8], cx: &mut Context<Self>) -> Result<Changes, StoreError> {
        let kept = self.anchored();
        let changes = self.store.import(updates)?;
        self.outside += 1;
        if let Some(selection) = kept.and_then(|kept| self.resolved(&kept)) {
            self.selection = selection;
        }
        self.settle();
        self.edited_as(EditorEvent::Merged, cx);
        Ok(changes)
    }

    /// Applies a transaction built by a command, as one undo step.
    /// The selection goes where the transaction says; when it says
    /// nothing, a text selection follows the text it was on: text put
    /// in before an end, or right at it, moves that end on, and text
    /// taken out before it pulls it back. `false` when the editor is
    /// read-only or the store refused the transaction; nothing changed
    /// then and no event is sent.
    pub fn apply(&mut self, tx: Transaction, cx: &mut Context<Self>) -> bool {
        self.run_mapped(Some(tx), true, cx)
    }

    /// The ends of a text selection as anchors that follow edits, in a
    /// block's text or in a cell's: a cell's follow its row and column
    /// as they move. An end inside a grapheme, where no anchor can be
    /// taken, is anchored at the start of that grapheme, where
    /// [`EditorState::resolved`] would move it back to anyway.
    pub(crate) fn anchored(&self) -> Option<(Anchor, Anchor)> {
        match &self.selection {
            Selection::Text { anchor, head } => Some((
                self.store.anchor(self.on_grapheme(*anchor))?,
                self.store.anchor(self.on_grapheme(*head))?,
            )),
            Selection::CellText { table, cell, anchor, head, affinity } => Some((
                self.cell_anchor(*table, *cell, *anchor, Affinity::After)?,
                self.cell_anchor(*table, *cell, *head, *affinity)?,
            )),
            _ => None,
        }
    }

    /// Where anchored ends are now, as a text selection. `None` when an
    /// end's block is gone, or its cell's row or column, which
    /// [`EditorState::settle`] then mends.
    pub(crate) fn resolved(&self, (anchor, head): &(Anchor, Anchor)) -> Option<Selection> {
        if anchor.cell().is_some() {
            let (anchor, head) = (self.store.resolve_cell(anchor)?, self.store.resolve_cell(head)?);
            return Some(Selection::CellText {
                table: head.table,
                cell: head.cell,
                anchor: anchor.offset,
                head: head.offset,
                affinity: head.affinity,
            });
        }
        let anchor = self.on_grapheme(self.store.resolve(anchor)?);
        let head = self.on_grapheme(self.store.resolve(head)?);
        Some(Selection::Text { anchor, head })
    }

    /// An anchor in a cell's text, at the start of the grapheme `offset`
    /// is in.
    fn cell_anchor(
        &self,
        table: BlockId,
        cell: CellKey,
        offset: usize,
        affinity: Affinity,
    ) -> Option<Anchor> {
        let doc = self.snapshot();
        let text = doc.get(table)?.content.table()?.cell(cell).map_or("", InlineText::text);
        let offset = offset.min(text.len());
        let offset =
            if is_grapheme_boundary(text, offset) { offset } else { prev_grapheme(text, offset) };
        self.store.cell_anchor(table, cell, offset, affinity)
    }

    /// The position, moved back to a grapheme boundary when text put
    /// in next to it joined the grapheme it was after.
    fn on_grapheme(&self, mut at: Position) -> Position {
        let text = self.text_of(at.block);
        if !is_grapheme_boundary(&text, at.offset) {
            at.offset = prev_grapheme(&text, at.offset);
        }
        at
    }
}
