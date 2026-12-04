// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Toggles: a block whose children can be hidden. Whether a toggle is
//! collapsed belongs to this view, not to the document, so collapsing
//! one is not an edit: it is not undone, saved or sent to other
//! replicas, and every toggle starts open.

use editor_model::{BlockId, Document, Position, Selection, kinds};
use ui::base::PressableExt as _;
use ui::component::{ActiveTheme as _, Icon, IconName, PressTintExt as _, Sizable as _};
use ui::{
    AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, Styled as _, Window, div,
};

use crate::block_menu::GUTTER_REMS;
use crate::state::EditorState;

impl EditorState {
    /// Whether a toggle's children are hidden.
    pub fn is_collapsed(&self, id: BlockId) -> bool {
        self.collapsed.contains(&id)
    }

    /// Hides or shows a toggle's children. A selection inside them
    /// moves to the end of the toggle's own text first. Anything that
    /// is not a toggle stays as it is.
    pub fn set_collapsed(&mut self, id: BlockId, collapsed: bool, cx: &mut Context<Self>) {
        let doc = self.snapshot();
        if !doc.get(id).is_some_and(|block| block.kind.is(kinds::TOGGLE)) {
            return;
        }
        if !collapsed {
            if self.collapsed.remove(&id) {
                cx.notify();
            }
            return;
        }
        let inside = |at: Option<Position>| at.is_some_and(|at| doc.is_ancestor(id, at.block));
        let (anchor, head) = match &self.selection {
            Selection::Text { anchor, head } => (Some(*anchor), Some(*head)),
            Selection::Blocks(blocks) => (blocks.first().map(|b| Position::new(*b, 0)), None),
            Selection::Cells { .. } => (None, None),
        };
        self.collapsed.insert(id);
        if inside(anchor) || inside(head) {
            let end = doc.get(id).map_or(0, |block| block.content.len());
            self.select(Selection::caret(id, end), cx);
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

    /// Whether a block is inside a collapsed toggle, and so not drawn.
    pub fn is_hidden(&self, doc: &Document, id: BlockId) -> bool {
        if self.collapsed.is_empty() {
            return false;
        }
        let mut at = doc.parent(id);
        while let Some(parent) = at {
            if self.collapsed.contains(&parent) {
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
            Selection::Cells { table, .. } => vec![*table],
        };
        for id in ends {
            let mut at = doc.parent(id);
            while let Some(parent) = at {
                self.collapsed.remove(&parent);
                at = doc.parent(parent);
            }
        }
    }
}

/// The triangle before a toggle's text: it points right while the
/// toggle is collapsed and down while it is open, and a press flips
/// it. It shows the pointing hand and takes the hover and press wash.
pub(crate) fn disclosure(
    id: BlockId,
    key: u64,
    collapsed: bool,
    state: &Entity<EditorState>,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let state = state.clone();
    let icon = if collapsed { IconName::ChevronRight } else { IconName::ChevronDown };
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
