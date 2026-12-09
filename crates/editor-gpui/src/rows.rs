// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! One frame's rows. The view lists every block in document order; the
//! list asks for the rows it is about to show, and only those blocks
//! are turned into elements.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use editor_model::{Block, BlockId, Document, kinds};
use ui::base::text::editor_host::{BlockNode, FlowPosition, RenderContext};
use ui::component::ActiveTheme as _;
use ui::{
    AnyElement, App, Entity, FocusHandle, Hsla, IntoElement as _, ParentElement as _, Styled as _,
    Window, div,
};

use crate::block_menu::{handle, row_with_handle};
use crate::code::code_block;
use crate::colors::Highlights;
use crate::contents::{callout, table_of_contents};
use crate::custom::CustomRows;
use crate::nodes::hint_for;
use crate::projection::Projection;
use crate::state::EditorState;
use crate::surface::SharedFrame;
use crate::toggle::disclosure;
use crate::unknown::unknown_block;

/// How far each level of nesting is indented, in rems.
pub(crate) const INDENT_REMS: f32 = 1.5;

/// A stable number per block: its leaf key and its element ID.
#[derive(Default)]
pub struct Keys {
    map: HashMap<BlockId, u64>,
    next: u64,
}

impl Keys {
    /// The block's key, made on first use.
    pub fn of(&mut self, id: BlockId) -> u64 {
        *self.map.entry(id).or_insert_with(|| {
            self.next += 1;
            self.next
        })
    }

    pub fn get(&self, id: BlockId) -> Option<u64> {
        self.map.get(&id).copied()
    }
}

pub type SharedKeys = Rc<RefCell<Keys>>;

/// The rows asked for this frame, by index: each one's key and block.
pub type Drawn = Rc<RefCell<BTreeMap<usize, (u64, BlockId)>>>;

/// Everything a row needs to draw itself.
pub struct Rows {
    pub doc: Document,
    pub order: Rc<Vec<BlockId>>,
    pub keys: SharedKeys,
    pub highlight: Highlights,
    /// The color of a hint in an empty block.
    pub muted: Hsla,
    /// The block the caret is in, when the selection is a caret.
    pub caret_in: Option<BlockId>,
    pub drawn: Drawn,
    /// Places in runs of numbered items, worked out once per frame.
    pub numbers: RefCell<HashMap<BlockId, u32>>,
    /// Whose handles open the block menu.
    pub state: Entity<EditorState>,
    /// What the frame noted, for a table of contents' entries.
    pub frame: SharedFrame,
    /// The block whose menu is open, which keeps its handle shown.
    pub menu_for: Option<BlockId>,
    /// The editor's focus, which a press on a handle takes.
    pub focus: FocusHandle,
    /// The nodes kept from earlier frames.
    pub projection: Rc<RefCell<Projection>>,
    /// An app's block views, for the rows they draw.
    pub custom: CustomRows,
}

impl Rows {
    fn numbered(&self, id: BlockId) -> bool {
        self.doc.get(id).is_some_and(|block| block.kind.is(kinds::NUMBERED))
    }

    /// A numbered item's place in its run of numbered siblings, from
    /// one. Anything else is zero.
    fn number(&self, id: BlockId) -> u32 {
        if !self.numbered(id) {
            return 0;
        }
        if let Some(number) = self.numbers.borrow().get(&id) {
            return *number;
        }
        let siblings = self.doc.children(self.doc.parent(id));
        let at = self.doc.index_in_parent(id).unwrap_or(0).min(siblings.len());
        // Walk back to the start of the run, or to a sibling already
        // numbered this frame, then number forward from there.
        let mut numbers = self.numbers.borrow_mut();
        let mut start = at;
        let mut before = 0;
        while start > 0 && self.numbered(siblings[start - 1]) {
            if let Some(known) = numbers.get(&siblings[start - 1]) {
                before = *known;
                break;
            }
            start -= 1;
        }
        for (offset, sibling) in siblings[start..=at.min(siblings.len() - 1)].iter().enumerate() {
            numbers.insert(*sibling, before + offset as u32 + 1);
        }
        numbers.get(&id).copied().unwrap_or(1)
    }

    /// The node for a block, from earlier frames when nothing it is
    /// made from changed.
    fn node(&self, block: &Block) -> Rc<BlockNode> {
        let key = self.keys.borrow_mut().of(block.id);
        let (number, hint) = (self.number(block.id), self.hint(block));
        self.projection.borrow_mut().node(&self.doc, block, key, number, self.highlight, hint)
    }

    /// An empty block of text with the caret in it says what can be
    /// typed there.
    fn hint(&self, block: &Block) -> Option<&'static str> {
        (self.caret_in == Some(block.id)
            && block.content.is_empty()
            && self.doc.registry().is_known(&block.kind))
        .then(|| hint_for(block))
        .flatten()
    }

    /// The element for the row at `ix`.
    pub fn row(&self, ix: usize, window: &mut Window, cx: &mut App) -> AnyElement {
        let block = self.order.get(ix).and_then(|id| Some((*id, self.doc.get(*id)?)));
        let Some((id, block)) = block else { return div().into_any_element() };
        let key = self.keys.borrow_mut().of(id);
        self.drawn.borrow_mut().insert(ix, (key, id));
        let node = self.node(block);
        let hint = self.hint(block);
        // Spacing depends on what comes before, so build that too.
        let before = ix
            .checked_sub(1)
            .and_then(|at| self.order.get(at))
            .and_then(|id| self.doc.get(*id))
            .map(|block| self.node(block));
        let last = ix + 1 == self.order.len();
        let flow = match &before {
            Some(before) => FlowPosition::at(&[before, &node], 1, last),
            None => FlowPosition::at(&[&node], 0, last),
        };
        let depth = self.doc.depth(id).saturating_sub(1);
        // Left alone, a click on a link would open whatever it points
        // at. Here it takes the command modifier: a link to a block of
        // this document goes to it, and only web and mail addresses open,
        // through the app's host when it gave one.
        let (state, view) = (self.state.clone(), self.custom.view.clone());
        let mut rcx = RenderContext::from_app(cx).on_link_click(move |url, event, _, cx| {
            if event.modifiers().secondary(cx) {
                let host = view.as_ref().and_then(|view| view.upgrade());
                let host = host.and_then(|view| view.read(cx).host().cloned());
                crate::host::open_link(&state, host.as_ref(), url, cx);
            }
        });
        if let Some(hint) = hint {
            rcx = rcx.with_foreground_ranges(key, vec![(0..hint.len(), self.muted)]);
        }
        let colors = crate::colors::block_color_ranges(&block.content, cx);
        if !colors.is_empty() {
            rcx = rcx.with_foreground_ranges(key, colors);
        }
        let indent = window.rem_size() * INDENT_REMS * depth as f32;
        let grip = match self.state.read(cx).preset().has_block_menu() {
            true => {
                let shown = self.menu_for == Some(id);
                handle(id, key, shown, &self.state, &self.focus, window, cx)
            }
            false => div().into_any_element(),
        };
        let known = self.doc.registry().is_known(&block.kind);
        let node = match block.kind.as_str() {
            _ if !known => unknown_block(&self.doc, block, key, &self.state, &self.focus, cx),
            _ if self.custom.draws(&self.doc, block) => {
                let (doc, state, focus) = (&self.doc, &self.state, &self.focus);
                match self.custom.render(doc, block, key, state, focus, window, cx) {
                    Some(row) => row,
                    None => unknown_block(doc, block, key, state, focus, cx),
                }
            }
            kinds::TABLE_OF_CONTENTS => {
                table_of_contents(&self.doc, key, &self.state, &self.frame, cx)
            }
            kind => {
                let node =
                    node.render_with_id(("editor-block", key as usize), flow, &rcx, window, cx);
                match kind {
                    kinds::CALLOUT => callout(block, node, cx),
                    kinds::CODE => code_block(block, key, node, &self.state, &self.frame, cx),
                    kinds::TOGGLE => {
                        let collapsed = self.state.read(cx).is_collapsed(id);
                        let open = disclosure(id, key, collapsed, &self.state, window, cx);
                        let text = div().flex_1().min_w_0().child(node);
                        div().flex().flex_row().child(open).child(text).into_any_element()
                    }
                    _ => node,
                }
            }
        };
        // A background tune colors the whole row, from where its text starts.
        let background = block.tunes.get(editor_blocks::BACKGROUND_TUNE).and_then(|v| v.as_text());
        let node = match background.and_then(|name| crate::colors::background_color(name, cx)) {
            Some(fill) => div().bg(fill).rounded(cx.theme().radius).child(node).into_any_element(),
            None => node,
        };
        row_with_handle(id, node, grip, indent, &self.frame, window)
    }
}
