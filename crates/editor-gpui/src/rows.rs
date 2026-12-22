// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! One frame's rows. The view lists every block in document order; the
//! list asks for the rows it is about to show, and only those blocks
//! are turned into elements.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use editor_model::{Block, BlockId, CellKey, Document, kinds};
use ui::base::TestSupportExt as _;
use ui::base::text::editor_host::{BlockNode, FlowPosition, RenderContext};
use ui::component::ActiveTheme as _;
use ui::{
    AnyElement, App, Entity, FocusHandle, Hsla, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, Window, div,
};

use crate::block_handle::{GUTTER_REMS, handle, row_with_handle};
use crate::callout::{callout, inside_callouts};
use crate::code::code_block;
use crate::colors::Highlights;
use crate::contents::table_of_contents;
use crate::custom::CustomRows;
use crate::direction::{draws_marker, list_item, quote, row_from, starts_right};
use crate::flat::{Flat, drawn_table};
use crate::labels::{Labels, MentionKey};
use crate::nodes::hint_for;
use crate::projection::Projection;
use crate::state::EditorState;
use crate::surface::SharedFrame;
use crate::toggle::disclosure;
use crate::unknown::unknown_block;

/// How far each level of nesting is indented, in rems.
pub(crate) const INDENT_REMS: f32 = 1.5;

/// A stable number per block, and per table cell: its leaf key and its
/// element ID.
#[derive(Default)]
pub struct Keys {
    map: HashMap<BlockId, u64>,
    cells: HashMap<(BlockId, CellKey), u64>,
    /// The cell each cell key is for.
    of_key: HashMap<u64, (BlockId, CellKey)>,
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

    /// A cell's key, made on first use (B38).
    pub fn of_cell(&mut self, table: BlockId, cell: CellKey) -> u64 {
        if let Some(key) = self.cells.get(&(table, cell)) {
            return *key;
        }
        self.next += 1;
        self.cells.insert((table, cell), self.next);
        self.of_key.insert(self.next, (table, cell));
        self.next
    }

    /// The table and cell whose leaf has the key `key`.
    pub fn cell_of(&self, key: u64) -> Option<(BlockId, CellKey)> {
        self.of_key.get(&key).copied()
    }

    pub fn get_cell(&self, table: BlockId, cell: CellKey) -> Option<u64> {
        self.cells.get(&(table, cell)).copied()
    }
}

pub type SharedKeys = Rc<RefCell<Keys>>;

/// The rows asked for this frame, by index: each one's key and block.
/// A block drawn inside a row, such as one in a column, comes after the
/// row's own with a second number above zero.
pub type Drawn = Rc<RefCell<BTreeMap<(usize, usize), (u64, BlockId)>>>;

/// Everything a row needs to draw itself.
pub struct Rows {
    pub doc: Document,
    pub order: Rc<Vec<Flat>>,
    pub keys: SharedKeys,
    pub highlight: Highlights,
    /// The color of a hint in an empty block.
    pub muted: Hsla,
    /// The block the caret is in, when the selection is a caret.
    pub caret_in: Option<BlockId>,
    pub drawn: Drawn,
    /// Places in runs of numbered items, worked out once per frame.
    pub numbers: RefCell<HashMap<String, HashMap<BlockId, u32>>>,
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
    /// Table rows asked for this frame whose cells are not read yet:
    /// drawn as skeletons, and read before the next frame.
    pub missed: crate::lazy_rows::Missed,
    /// Tables' sideways offsets and their cells' heights.
    pub tables: crate::table_scroll::SharedTables,
    /// The cells the selection covers, drawn as selected.
    pub painted: crate::cell_paint::Painted,
}

impl Rows {
    fn numbered(&self, id: BlockId) -> bool {
        self.doc.get(id).is_some_and(|block| block.kind.is(kinds::NUMBERED))
    }

    /// A numbered item's place in its run of numbered siblings, from
    /// one. Anything else is zero.
    fn number(&self, id: BlockId) -> u32 {
        match self.numbered(id) {
            true => self.place_in_run(id, kinds::NUMBERED),
            false => 0,
        }
    }

    /// A block's place in its run of siblings of type `kind`, from one.
    fn place_in_run(&self, id: BlockId, kind: &str) -> u32 {
        let of_kind = |id: BlockId| self.doc.get(id).is_some_and(|block| block.kind.is(kind));
        let mut numbers = self.numbers.borrow_mut();
        let numbers = numbers.entry(kind.to_owned()).or_default();
        if let Some(number) = numbers.get(&id) {
            return *number;
        }
        let siblings = self.doc.children(self.doc.parent(id));
        let at = self.doc.index_in_parent(id).unwrap_or(0).min(siblings.len());
        // Walk back to the start of the run, or to a sibling already
        // numbered this frame, then number forward from there.
        let mut start = at;
        let mut before = 0;
        while start > 0 && of_kind(siblings[start - 1]) {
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

    /// What the row of `block` is to assistive technology (B15).
    fn row_role(&self, block: &editor_model::Block, cx: &App) -> Option<crate::row_roles::RowRole> {
        let kind = block.kind.as_str();
        let list = matches!(kind, kinds::BULLETED | kinds::NUMBERED);
        let place = if list { self.place_in_run(block.id, kind) as usize } else { 0 };
        let collapsed = self.state.read(cx).is_collapsed(block.id);
        let text = block.content.text();
        crate::row_roles::row_role(kind, &block.props, text, place, collapsed)
    }

    /// The node for a block, from earlier frames when nothing it is
    /// made from changed, and the mentions in it.
    fn node(
        &self,
        block: &Block,
        window: &mut Window,
        cx: &mut App,
    ) -> (Rc<BlockNode>, Rc<[MentionKey]>) {
        let key = self.keys.borrow_mut().of(block.id);
        let (number, hint) = (self.number(block.id), self.hint(block, window, cx));
        let rtl = starts_right(&self.doc, block.id, cx);
        let media = self.custom.media.borrow();
        let mut projection = self.projection.borrow_mut();
        projection.node(&self.doc, block, key, number, self.highlight, hint, rtl, &media.labels)
    }

    /// Asks the host for the current labels of the mentions in a row
    /// being drawn, each once while the editor lives.
    fn ask_labels(&self, mentions: &[MentionKey], cx: &mut App) {
        let (Some(host), Some(view)) = (&self.custom.host, &self.custom.view) else { return };
        if !mentions.is_empty() {
            Labels::ask(&self.custom.media, host, mentions, view, cx);
        }
    }

    /// An empty block of text with the caret in it says what can be
    /// typed there: the standard type's name, or what an app's view
    /// gives.
    fn hint(&self, block: &Block, window: &mut Window, cx: &mut App) -> Option<SharedString> {
        let shown = self.caret_in == Some(block.id)
            && block.content.is_empty()
            && self.doc.edits_text(block.id);
        if !shown {
            return None;
        }
        if let Some(hint) = hint_for(block) {
            return Some(SharedString::new_static(hint));
        }
        let (doc, state, focus) = (&self.doc, &self.state, &self.focus);
        self.custom.hint(doc, block, state, focus, window, cx)
    }

    /// The element for the row at `ix`.
    pub fn row(&self, ix: usize, window: &mut Window, cx: &mut App) -> AnyElement {
        let Some(flat) = self.order.get(ix).copied() else { return div().into_any_element() };
        if drawn_table(&self.doc, flat.block).is_some() {
            return self.table_row(ix, flat, window, cx);
        }
        if crate::columns_view::is_column_list(&self.doc, flat.block) {
            return crate::columns_view::column_list_row(self, ix, flat.block, window, cx);
        }
        let before = ix.checked_sub(1).and_then(|at| self.order.get(at)).map(|flat| flat.block);
        let last = ix + 1 == self.order.len();
        self.block_row((ix, 0), flat.block, before, last, 0, window, cx)
    }

    /// The element of one block: `slot` is where it is noted as drawn,
    /// `before` the block drawn above it, and `lift` how many levels of
    /// nesting its indent leaves out (those of the columns around it).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn block_row(
        &self,
        slot: (usize, usize),
        id: BlockId,
        before: Option<BlockId>,
        last: bool,
        lift: usize,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let Some(block) = self.doc.get(id) else { return div().into_any_element() };
        let key = self.keys.borrow_mut().of(id);
        self.drawn.borrow_mut().insert(slot, (key, id));
        let (node, mentions) = self.node(block, window, cx);
        self.ask_labels(&mentions, cx);
        let hint = self.hint(block, window, cx);
        // Spacing depends on what comes before, so build that too.
        // A table's own node has no text and is not kept: it changes with
        // every keystroke in a cell.
        let before = before.and_then(|before| match drawn_table(&self.doc, before) {
            Some(_) => Some(Rc::new(BlockNode::Paragraph(Default::default()))),
            None => Some(self.node(self.doc.get(before)?, window, cx).0),
        });
        let flow = match &before {
            Some(before) => FlowPosition::at(&[before, &node], 1, last),
            None => FlowPosition::at(&[&node], 0, last),
        };
        let depth = self.doc.depth(id).saturating_sub(1 + lift);
        let mut rcx = self.render_context(cx);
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
        let (doc, state, focus) = (&self.doc, &self.state, &self.focus);
        // An app's view draws its block; a block with text gets the
        // element of its text to place. One whose view is not called or
        // panicked is drawn as an unknown block, or as its text alone.
        let custom = known && self.custom.draws(block);
        let text = custom && doc.edits_text(id);
        // A type without text that has a view is never drawn as text,
        // also while its view is not called.
        let opaque = known && self.custom.has_view(block) && !doc.edits_text(id);
        let drawn = match custom {
            true => {
                let element = text.then(|| {
                    node.render_with_id(("editor-block", key as usize), flow, &rcx, window, cx)
                });
                self.custom.render(doc, block, key, element, state, focus, window, cx)
            }
            false => None,
        };
        let node = match drawn {
            Some(row) => row,
            None => self.standard(block, node, flow, &rcx, opaque, window, cx),
        };
        self.finish(block, node, grip, indent, window, cx)
    }

    /// A row's content with its background tune, the frames of the
    /// blocks around it and its handle.
    pub(crate) fn finish(
        &self,
        block: &Block,
        node: AnyElement,
        grip: AnyElement,
        indent: ui::Pixels,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let id = block.id;
        // A background tune colors the whole row, from where its text starts.
        let background = block.tunes.get(editor_blocks::BACKGROUND_TUNE).and_then(|v| v.as_text());
        let node = match background.and_then(|name| crate::colors::background_color(name, cx)) {
            Some(fill) => div().bg(fill).rounded(cx.theme().radius).child(node).into_any_element(),
            None => node,
        };
        let frames = self.custom.frames(&self.doc, block, &self.state, &self.focus, window, cx);
        let (gutter, step) = (window.rem_size() * GUTTER_REMS, window.rem_size() * INDENT_REMS);
        let state = self.state.read(cx);
        let collapsed = |toggle| state.is_collapsed(toggle);
        let mut marks = inside_callouts(&self.doc, id, &collapsed, gutter, step, cx);
        marks.extend(crate::custom::frame_marks(&frames, gutter, step, cx));
        self.frame.borrow_mut().marks.insert(id, marks.len());
        let rtl = starts_right(&self.doc, id, cx);
        let role = self.row_role(block, cx);
        let key = self.keys.borrow_mut().of(id);
        let row = row_with_handle(id, node, grip, (indent, rtl), marks, &self.frame, window);
        match role {
            Some(role) => {
                let out = div().id(("editor-row", key as usize)).w_full().child(row);
                crate::row_roles::with_role(out, &role).test_support().into_any_element()
            }
            None => row,
        }
    }

    /// How text in a row is drawn. Left alone, a click on a link would
    /// open whatever it points at. Here it takes the command modifier: a
    /// link to a block of this document goes to it, and only web and
    /// mail addresses open, through the app's host when it gave one.
    pub(crate) fn render_context(&self, cx: &App) -> RenderContext {
        let (state, view) = (self.state.clone(), self.custom.view.clone());
        RenderContext::from_app(cx).on_link_click(move |url, event, _, cx| {
            if event.modifiers().secondary(cx) {
                // A view that is gone opens nothing: its host, if it had
                // one, cannot be asked, and the platform must not be.
                let host = match view.as_ref().map(|view| view.upgrade()) {
                    Some(None) => return,
                    Some(Some(view)) => view.read(cx).host().cloned(),
                    None => None,
                };
                crate::host::open_link(&state, host.as_ref(), url, cx);
            }
        })
    }

    /// A row drawn by the editor itself: an unknown block (also one of
    /// an app's types whose view did not draw it), a table of contents,
    /// or the block's node.
    #[allow(clippy::too_many_arguments)]
    fn standard(
        &self,
        block: &Block,
        node: Rc<BlockNode>,
        flow: FlowPosition,
        rcx: &RenderContext,
        unknown: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let (id, key) = (block.id, self.keys.borrow_mut().of(block.id));
        let (doc, state, focus) = (&self.doc, &self.state, &self.focus);
        match block.kind.as_str() {
            kinds::EMBED if doc.registry().is_known(&block.kind) => {
                crate::embed_rows::embed_card(doc, block, key, &self.custom, state, focus, cx)
            }
            kinds::BUTTON if doc.registry().is_known(&block.kind) => {
                crate::buttons::button_row(doc, block, key, &self.custom, state, focus, cx)
            }
            kinds::SYNCED if doc.registry().is_known(&block.kind) => {
                crate::synced_rows::synced_row(doc, block, key, &self.custom, state, focus, cx)
            }
            _ if unknown
                || !doc.registry().is_known(&block.kind)
                || doc.registry().content(&block.kind) == editor_model::ContentKind::Table =>
            {
                unknown_block(doc, block, key, state, focus, cx)
            }
            kinds::TABLE_OF_CONTENTS => table_of_contents(doc, key, state, &self.frame, cx),
            kinds::IMAGE | kinds::FILE => {
                crate::media_rows::media_row(block, key, &self.custom, state, cx)
            }
            kinds::BOOKMARK => {
                crate::media_rows::bookmark_row(block, key, &self.custom, state, window, cx)
            }
            kinds::QUOTE if starts_right(doc, id, cx) => quote(&node, key, flow, rcx, window, cx),
            kind => {
                let rtl = starts_right(doc, id, cx);
                let node =
                    node.render_with_id(("editor-block", key as usize), flow, rcx, window, cx);
                match kind {
                    _ if draws_marker(block, rtl) => {
                        list_item(block, self.number(id), node, window, cx)
                    }
                    kinds::CALLOUT => callout(doc, block, key, node, rtl, state, &self.frame, cx),
                    kinds::EQUATION => crate::contents::equation(block, node, cx),
                    kinds::CODE => code_block(block, key, node, state, &self.frame, cx),
                    kinds::TOGGLE => {
                        let collapsed = state.read(cx).is_collapsed(id);
                        let open = disclosure(id, key, (collapsed, rtl), state, window, cx);
                        let text = div().flex_1().min_w_0().child(node);
                        row_from(rtl).child(open).child(text).into_any_element()
                    }
                    _ => node,
                }
            }
        }
    }
}
