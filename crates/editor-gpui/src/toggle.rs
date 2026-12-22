// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Toggles: a block whose children can be hidden. Whether a toggle is
//! collapsed belongs to this view, not to the document, so collapsing
//! one is not an edit: it is not undone, saved or sent to other
//! replicas, and every toggle starts open. A host that wants it kept
//! reads [`EditorState::collapsed_toggles`], hears of changes through
//! [`EditorState::fold_changes`], and puts it back with
//! [`EditorState::set_collapsed_toggles`].

use editor_model::{BlockId, Document, Position, Selection, kinds};
use ui::base::PressableExt as _;
use ui::component::{ActiveTheme as _, Icon, IconName, PressTintExt as _, Sizable as _};
use ui::{
    AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, Styled as _, Window, div,
};

use crate::block_handle::GUTTER_REMS;
use crate::state::EditorState;

impl EditorState {
    /// Whether a toggle's children are hidden.
    pub fn is_collapsed(&self, id: BlockId) -> bool {
        self.collapsed.contains(&id)
    }

    /// Hides or shows a toggle's children. A text selection with an
    /// end inside them moves to the end of the toggle's own text; a
    /// block selection lets go of the blocks inside them, and moves
    /// there too if none is left. Anything that
    /// is not a toggle stays as it is.
    pub fn set_collapsed(&mut self, id: BlockId, collapsed: bool, cx: &mut Context<Self>) {
        let doc = self.snapshot();
        if !doc.get(id).is_some_and(|block| block.kind.is(kinds::TOGGLE)) {
            return;
        }
        if !collapsed {
            if self.collapsed.remove(&id) {
                self.folds += 1;
                cx.notify();
            }
            return;
        }
        let inside = |at: &Position| doc.is_ancestor(id, at.block);
        if self.collapsed.insert(id) {
            self.folds += 1;
        }
        let end = Selection::caret(id, doc.get(id).map_or(0, |block| block.content.len()));
        match &self.selection {
            Selection::Text { anchor, head } if inside(anchor) || inside(head) => {
                self.select(end, cx);
            }
            Selection::Blocks(blocks) if blocks.iter().any(|b| doc.is_ancestor(id, *b)) => {
                let kept: Vec<BlockId> =
                    blocks.iter().copied().filter(|b| !doc.is_ancestor(id, *b)).collect();
                self.select(if kept.is_empty() { end } else { Selection::Blocks(kept) }, cx);
            }
            // A table folded away takes the selection in its cells along.
            Selection::Cells { table, .. } | Selection::CellText { table, .. }
                if doc.is_ancestor(id, *table) =>
            {
                self.select(end, cx);
            }
            _ => {}
        }
        cx.notify();
    }

    /// Collapses an open toggle or opens a collapsed one: the block
    /// the caret is in, or the nearest toggle around it.
    pub fn toggle_collapsed(&mut self, cx: &mut Context<Self>) {
        let Some(head) = self.head() else { return };
        let doc = self.snapshot();
        let mut at = Some(head.block);
        while let Some(id) = at {
            if doc.get(id).is_some_and(|block| block.kind.is(kinds::TOGGLE)) {
                let collapsed = !self.is_collapsed(id);
                return self.set_collapsed(id, collapsed, cx);
            }
            at = doc.parent(id);
        }
    }

    /// Forgets collapsed toggles that are gone or are no longer
    /// toggles, after an edit here or from another replica, so that a
    /// block turned into another kind shows its children again and
    /// stays open if it is turned back.
    pub(crate) fn prune_collapsed(&mut self) {
        if self.collapsed.is_empty() {
            return;
        }
        let doc = self.snapshot();
        let before = self.collapsed.len();
        self.collapsed.retain(|id| is_toggle(&doc, *id));
        if self.collapsed.len() != before {
            self.folds += 1;
        }
    }

    /// The collapsed toggles, in document order: what a host saves to
    /// open the document as it was left.
    pub fn collapsed_toggles(&self) -> Vec<BlockId> {
        if self.collapsed.is_empty() {
            return Vec::new();
        }
        let doc = self.snapshot();
        doc.flat().into_iter().filter(|id| self.collapsed.contains(id)).collect()
    }

    /// Collapses the given toggles and opens every other one: how a
    /// host puts back what [`Self::collapsed_toggles`] gave. A block
    /// that is gone or is not a toggle is passed over, and the
    /// selection leaves what is hidden as with [`Self::set_collapsed`].
    pub fn set_collapsed_toggles(
        &mut self,
        ids: impl IntoIterator<Item = BlockId>,
        cx: &mut Context<Self>,
    ) {
        let wanted: std::collections::HashSet<BlockId> = ids.into_iter().collect();
        let open: Vec<BlockId> =
            self.collapsed.iter().copied().filter(|id| !wanted.contains(id)).collect();
        for id in open {
            self.set_collapsed(id, false, cx);
        }
        for id in wanted {
            if !self.collapsed.contains(&id) {
                self.set_collapsed(id, true, cx);
            }
        }
    }

    /// Counts the changes to which toggles are collapsed, by the keys,
    /// the pointer, the selection opening one, an edit turning one into
    /// another kind or [`Self::set_collapsed_toggles`]. A host that
    /// saves them compares it with the count it last saw.
    pub fn fold_changes(&self) -> u64 {
        self.folds
    }

    /// Whether a block is inside a collapsed toggle, and so not drawn.
    /// Only a block that is still a toggle hides anything.
    pub fn is_hidden(&self, doc: &Document, id: BlockId) -> bool {
        if self.collapsed.is_empty() {
            return false;
        }
        let mut at = doc.parent(id);
        while let Some(parent) = at {
            if self.collapsed.contains(&parent) && is_toggle(doc, parent) {
                return true;
            }
            at = doc.parent(parent);
        }
        false
    }

    /// The blocks drawn as rows, in document order: all but those
    /// inside a collapsed toggle.
    pub fn visible_order(&self, doc: &Document) -> Vec<BlockId> {
        let order = doc.flat();
        if self.collapsed.is_empty() {
            return order;
        }
        order.into_iter().filter(|id| !self.is_hidden(doc, *id)).collect()
    }

    /// Opens every toggle around the selection's ends, so that what is
    /// selected is drawn: after find, paste or undo puts it in one.
    pub(crate) fn reveal_selection(&mut self) {
        if self.collapsed.is_empty() {
            return;
        }
        let doc = self.snapshot();
        let ends: Vec<BlockId> = match &self.selection {
            Selection::Text { anchor, head } => vec![anchor.block, head.block],
            Selection::Blocks(blocks) => blocks.clone(),
            Selection::Cells { table, .. } | Selection::CellText { table, .. } => vec![*table],
            _ => Vec::new(),
        };
        for id in ends {
            let mut at = doc.parent(id);
            while let Some(parent) = at {
                if self.collapsed.remove(&parent) {
                    self.folds += 1;
                }
                at = doc.parent(parent);
            }
        }
    }
}

fn is_toggle(doc: &Document, id: BlockId) -> bool {
    doc.get(id).is_some_and(|block| block.kind.is(kinds::TOGGLE))
}

/// The triangle before a toggle's text: it points right while the
/// toggle is collapsed and down while it is open, and a press flips
/// it. It shows the pointing hand and takes the hover and press wash.
pub(crate) fn disclosure(
    id: BlockId,
    key: u64,
    (collapsed, rtl): (bool, bool),
    state: &Entity<EditorState>,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let state = state.clone();
    let icon = match (collapsed, rtl) {
        (true, false) => IconName::ChevronRight,
        (true, true) => IconName::ChevronLeft,
        (false, _) => IconName::ChevronDown,
    };
    div()
        .id(("toggle-disclosure", key as usize))
        .flex_none()
        .w(window.rem_size() * GUTTER_REMS)
        .h(window.line_height())
        .flex()
        .items_center()
        .justify_center()
        .rounded(cx.theme().radius)
        .text_color(cx.theme().muted_foreground)
        .pressable(true)
        .press_tint(cx)
        .child(Icon::new(icon).small())
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            cx.stop_propagation();
            state.update(cx, |state, cx| state.set_collapsed(id, !collapsed, cx));
        })
        .into_any_element()
}
