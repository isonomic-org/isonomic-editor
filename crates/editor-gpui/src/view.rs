// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use editor_model::{BlockId, CellKey, Position, Selection};
use ui::base::Scrollbar;
use ui::base::input::InputState;
use ui::base::text::editor_host::Caret;
use ui::component::ActiveTheme as _;
use ui::prelude::FluentBuilder as _;
use ui::{
    AnyElement, App, Bounds, Context, Entity, FocusHandle, Focusable, InteractiveElement as _,
    IntoElement, ListAlignment, ListSizingBehavior, ListState, MouseButton, ParentElement as _,
    Pixels, Point, Render, Role, StatefulInteractiveElement as _, Styled as _, Subscription, Task,
    Window, div, list, px,
};

use crate::actions::*;
use crate::blink::Blink;
use crate::colors::Highlights;
use crate::find_bar::ReplaceDrawn;
use crate::flat::Flat;
use crate::projection::{Projection, ProjectionCounts};
use crate::rows::{Drawn, Rows, SharedKeys};
use crate::state::EditorState;
use crate::surface::{Head, SharedFrame, Surface};

/// How far past the window's edges rows are measured ahead of being
/// scrolled to.
const OVERDRAW: f32 = 600.;
/// Above this many new rows at once, every row not yet measured is
/// given an estimated height again, so the scrollbar is about right
/// before they are seen.
pub(crate) const ESTIMATE_ABOVE: usize = 64;

/// Draws an [`EditorState`] and routes input to it.
pub struct EditorView {
    pub(crate) state: Entity<EditorState>,
    pub(crate) focus: FocusHandle,
    pub(crate) frame: SharedFrame,
    /// A stable number per block: its leaf key and its element ID.
    pub(crate) keys: SharedKeys,
    pub(crate) dragging: bool,
    /// Whether blocks are being dragged by a handle.
    pub(crate) grabbing: bool,
    /// Whether the pointer rests on a to-do's box.
    pub(crate) over_checkbox: bool,
    /// Where the pointer is while a drag holds it past the top or the
    /// bottom, which scrolls a little more each frame.
    pub(crate) drag_past: Option<Point<Pixels>>,
    pub(crate) blink: Blink,
    /// Where the insert menu was last drawn.
    pub(crate) menu_drawn: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub(crate) block_menu_drawn: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub(crate) block_menu_scroll: crate::block_tunes::MenuScroll,
    /// The search bar's field, made the first time the bar opens.
    pub(crate) find_input: Option<Entity<InputState>>,
    pub(crate) replace_input: Option<Entity<InputState>>,
    pub(crate) replace_drawn: ReplaceDrawn,
    /// The link bar's field, and what the bar will link while it is open.
    pub(crate) link_input: Option<Entity<InputState>>,
    pub(crate) linking: Option<Selection>,
    /// The rows: every block in document order, of which the list
    /// draws the ones in view.
    pub(crate) list: ListState,
    pub(crate) listed: Rc<Vec<Flat>>,
    /// The rows and nodes kept between frames.
    pub(crate) projection: Rc<RefCell<Projection>>,
    pub(crate) drawn: Drawn,
    /// Table rows the last frame drew before their cells were read.
    pub(crate) missed: crate::lazy_rows::Missed,
    pub(crate) tables: crate::table_scroll::SharedTables,
    /// The next slice of the background read of table cells.
    pub(crate) idle: Option<Task<()>>,
    /// Whether the background read is held back, for tests.
    pub(crate) reads_held: bool,
    /// Set by the surface when the head's row turned out not to be
    /// drawn after all, to try once more on the next frame.
    reveal_again: Rc<Cell<bool>>,
    /// The list width that row heights were last estimated for.
    pub(crate) estimated: Rc<Cell<Pixels>>,
    /// The head's leaf and offset as of the last frame; a change scrolls
    /// it into view.
    last_head: Option<(u64, usize)>,
    /// A selection whose head is drawn after the character before it: at
    /// a wrap, on the line above. Any other selection drops it.
    pub(crate) upstream: Option<Selection>,
    /// An app's block views and their guard.
    pub(crate) custom: crate::custom::Custom,
    pub(crate) synced: crate::synced_view::SyncedViews,
    pub(crate) _observe: Subscription,
}

impl EditorView {
    pub fn new(state: Entity<EditorState>, cx: &mut Context<Self>) -> Self {
        let observe = Self::watch(&state, cx);
        Self {
            state,
            focus: cx.focus_handle(),
            frame: SharedFrame::default(),
            keys: SharedKeys::default(),
            dragging: false,
            grabbing: false,
            over_checkbox: false,
            drag_past: None,
            blink: Blink::default(),
            menu_drawn: Rc::default(),
            block_menu_drawn: Rc::default(),
            block_menu_scroll: Default::default(),
            find_input: None,
            replace_input: None,
            replace_drawn: ReplaceDrawn::default(),
            link_input: None,
            linking: None,
            list: ListState::new(0, ListAlignment::Top, px(OVERDRAW)),
            listed: Rc::default(),
            projection: Rc::default(),
            drawn: Drawn::default(),
            missed: Default::default(),
            tables: Default::default(),
            idle: None,
            reads_held: false,
            reveal_again: Rc::default(),
            estimated: Rc::default(),
            last_head: None,
            upstream: None,
            custom: Default::default(),
            synced: Default::default(),
            _observe: observe,
        }
    }

    pub fn state(&self) -> &Entity<EditorState> {
        &self.state
    }

    /// How many text leaves the last frame drew.
    pub fn drawn_leaves(&self) -> usize {
        self.frame.borrow().leaves.len()
    }

    /// How much work frames have done turning the document into rows
    /// and nodes. For tests.
    #[doc(hidden)]
    pub fn projection_counts(&self) -> ProjectionCounts {
        self.projection.borrow().counts()
    }

    /// The blocks the last frame listed as rows, in order, a table once
    /// however many rows it has. For tests.
    #[doc(hidden)]
    pub fn listed_rows(&self) -> Vec<BlockId> {
        let mut out: Vec<BlockId> = Vec::with_capacity(self.listed.len());
        for flat in self.listed.iter() {
            if flat.row.is_none() || out.last() != Some(&flat.block) {
                out.push(flat.block);
            }
        }
        out
    }

    /// How many rows the last frame listed, each table row one. For tests.
    #[doc(hidden)]
    pub fn listed_count(&self) -> usize {
        self.listed.len()
    }

    /// Where a block's text was drawn in the last frame.
    pub fn leaf_bounds(&self, id: BlockId) -> Option<Bounds<Pixels>> {
        let frame = self.frame.borrow();
        Some(frame.leaves.get(&self.keys.borrow().get(id)?)?.bounds())
    }

    /// Where a table cell's text was drawn in the last frame.
    pub fn cell_bounds(&self, table: BlockId, cell: CellKey) -> Option<Bounds<Pixels>> {
        let frame = self.frame.borrow();
        Some(frame.leaves.get(&self.keys.borrow().get_cell(table, cell)?)?.bounds())
    }

    /// Where a caret at this position was, or would be, drawn.
    pub fn caret_point(&self, at: Position) -> Option<Point<Pixels>> {
        let frame = self.frame.borrow();
        let leaf = frame.leaves.get(&self.keys.borrow().get(at.block)?)?;
        Some(leaf.position_for_caret(Caret::new(at.offset.min(leaf.len()))))
    }

    /// The document position nearest a point in the window.
    pub fn position_at(&self, at: Point<Pixels>, cx: &App) -> Option<Position> {
        let frame = self.frame.borrow();
        // The nearest leaf by height, then, for leaves side by side in
        // columns, by width.
        let mut best: Option<((Pixels, Pixels), u64, BlockId)> = None;
        let gap = |at: Pixels, low: Pixels, high: Pixels| {
            if at < low {
                low - at
            } else if at > high {
                at - high
            } else {
                px(0.)
            }
        };
        for (key, id) in &frame.order {
            let Some(leaf) = frame.leaves.get(key) else { continue };
            let bounds = leaf.bounds();
            let distance = (
                gap(at.y, bounds.origin.y, bounds.bottom()),
                gap(at.x, bounds.origin.x, bounds.right()),
            );
            if best.is_none_or(|(nearest, ..)| distance < nearest) {
                best = Some((distance, *key, *id));
            }
        }
        let (_, key, id) = best?;
        let index = frame.leaves.get(&key)?.index_for_position(at);
        let text = self.state.read(cx).text_of(id);
        let mut offset = index.min(text.len());
        while !text.is_char_boundary(offset) {
            offset -= 1;
        }
        Some(Position::new(id, offset))
    }
}

impl Focusable for EditorView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for EditorView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.drag_past_edge(window, cx);
        self.ask_block_menu_items(window, cx);
        self.take_press(cx);
        let doc = self.state.read(cx).snapshot();
        let (selection_color, caret_color) = (cx.theme().selection, cx.theme().caret);
        let order = self.projection.borrow_mut().order(&doc, self.state.read(cx));
        self.list_rows(&order);
        // The table rows about to be drawn are read first (B36).
        self.read_ahead(&order, window, cx);
        self.read_idle(cx);
        let quiet = self.is_quiet(window, cx);
        let (doc, selection) = {
            let state = self.state.read(cx);
            let shown =
                if quiet { Selection::Blocks(Vec::new()) } else { state.selection().clone() };
            (state.snapshot(), shown)
        };
        // The head is where the caret goes and what scrolling follows.
        let retry = self.reveal_again.take();
        let now = self.head_of(&selection, &order, false).map(|head| (head.key, head.offset));
        let reveal = now != self.last_head || retry;
        self.last_head = now;
        let head = self.head_of(&selection, &order, reveal);
        if let Some(Head { key, row: Some(row), .. }) = head
            && !retry
            && !self.frame.borrow().leaves.contains_key(&key)
        {
            // A head in a row that is not drawn is brought into the
            // list's view first; the surface then lines up the caret.
            self.list.scroll_to_reveal_item(row);
        }
        self.table_frame(&doc, &selection, window);
        let mut decorations = self.found_decorations(cx.theme().muted, cx);
        let (peer_ranges, peers) = self.peer_marks(&doc, &self.state.read(cx).peers(), cx);
        for (key, ranges) in peer_ranges {
            decorations.entry(key).or_default().extend(ranges);
        }
        for (key, ranges) in self.decorations(&doc, &selection, selection_color) {
            decorations.entry(key).or_default().extend(ranges);
        }
        self.drawn.borrow_mut().clear();
        {
            let mut frame = self.frame.borrow_mut();
            frame.contents.clear();
            frame.language_buttons.clear();
            frame.language_choices.clear();
            frame.icon_buttons.clear();
            frame.icon_choices.clear();
            frame.rows.clear();
            frame.from_right.clear();
            frame.marks.clear();
        }
        let custom = self.custom.frame(&doc, cx.weak_entity());
        let painted = crate::cell_paint::Painted::new(&doc, &selection);
        let rows = Rows {
            custom,
            frame: self.frame.clone(),
            doc,
            order,
            keys: self.keys.clone(),
            highlight: Highlights::new(selection_color, cx),
            muted: cx.theme().muted_foreground,
            caret_in: selection.head().filter(|_| selection.is_caret()).map(|head| head.block),
            drawn: self.drawn.clone(),
            numbers: Default::default(),
            projection: self.projection.clone(),
            missed: self.missed.clone(),
            tables: self.tables.clone(),
            painted,
            menu_for: self.state.read(cx).block_menu().map(|menu| menu.block),
            state: self.state.clone(),
            focus: self.focus.clone(),
        };
        // A compact editor is as tall as its rows; any other fills its
        // parent and scrolls.
        let grows = self.state.read(cx).grows();
        let rows = list(self.list.clone(), move |ix, window, cx| rows.row(ix, window, cx));
        let rows = match grows {
            true => rows.with_sizing_behavior(ListSizingBehavior::Infer).w_full(),
            false => rows.size_full(),
        };
        let surface = Surface {
            child: Some(rows.into_any_element()),
            peers,
            peer_bars: Vec::new(),
            decorations,
            frame: self.frame.clone(),
            drawn: self.drawn.clone(),
            head,
            caret_shown: self.blink.shown(),
            caret_color,
            focus: self.focus.clone(),
            view: cx.entity(),
            list: self.list.clone(),
            reveal,
            retry,
            again: self.reveal_again.clone(),
            estimated: self.estimated.clone(),
            page_list: self.page_list(),
        };
        let editor = div()
            .id("isonomic-editor")
            .key_context(CONTEXT)
            .on_key_down(cx.listener(Self::app_key))
            .track_focus(&self.focus)
            // Named, so that what has the focus in it is followed.
            .role(Role::Group)
            .aria_label("Editor")
            .relative()
            .w_full()
            .when(!grows, |this| this.h_full())
            .cursor(self.pointer_cursor())
            .on_action(cx.listener(|this, _: &Backspace, _, cx| {
                this.edit(cx, |s, cx| s.backspace(false, cx))
            }))
            .on_action(cx.listener(|this, _: &BackspaceWord, _, cx| {
                this.edit(cx, |s, cx| s.backspace(true, cx))
            }))
            .on_action(
                cx.listener(|this, _: &Delete, _, cx| this.edit(cx, |s, cx| s.delete(false, cx))),
            )
            .on_action(
                cx.listener(|this, _: &DeleteWord, _, cx| {
                    this.edit(cx, |s, cx| s.delete(true, cx))
                }),
            )
            .on_action(cx.listener(|this, _: &Find, window, cx| this.open_find(window, cx)))
            .on_action(cx.listener(|this, _: &EditLink, window, cx| this.open_link_bar(window, cx)))
            .on_action(
                cx.listener(|this, _: &FindNext, _, cx| {
                    this.edit(cx, |s, cx| s.find_next(true, cx))
                }),
            )
            .on_action(cx.listener(|this, _: &FindPrevious, _, cx| {
                this.edit(cx, |s, cx| s.find_next(false, cx))
            }))
            .on_action(cx.listener(|this, _: &Indent, _, cx| this.edit(cx, |s, cx| s.indent(cx))))
            .on_action(cx.listener(|this, _: &Outdent, _, cx| this.edit(cx, |s, cx| s.outdent(cx))))
            .on_action(
                cx.listener(|this, _: &SelectAll, _, cx| this.edit(cx, |s, cx| s.select_all(cx))),
            )
            .on_action(
                cx.listener(|this, _: &MoveToStart, _, cx| {
                    this.move_to_line_edge(false, false, cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &MoveToEnd, _, cx| this.move_to_line_edge(true, false, cx)),
            )
            .on_action(
                cx.listener(|this, _: &SelectToStart, _, cx| {
                    this.move_to_line_edge(false, true, cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &SelectToEnd, _, cx| this.move_to_line_edge(true, true, cx)),
            )
            .on_action(cx.listener(|this, _: &MoveWordLeft, _, cx| {
                this.edit(cx, |s, cx| s.move_by_word(false, false, cx))
            }))
            .on_action(cx.listener(|this, _: &MoveWordRight, _, cx| {
                this.edit(cx, |s, cx| s.move_by_word(true, false, cx))
            }))
            .on_action(cx.listener(|this, _: &SelectWordLeft, _, cx| {
                this.edit(cx, |s, cx| s.move_by_word(false, true, cx))
            }))
            .on_action(cx.listener(|this, _: &SelectWordRight, _, cx| {
                this.edit(cx, |s, cx| s.move_by_word(true, true, cx))
            }))
            .on_action(cx.listener(|this, _: &MoveToDocumentStart, _, cx| {
                this.edit(cx, |s, cx| s.move_to_document_edge(false, false, cx))
            }))
            .on_action(cx.listener(|this, _: &MoveToDocumentEnd, _, cx| {
                this.edit(cx, |s, cx| s.move_to_document_edge(true, false, cx))
            }))
            .on_action(cx.listener(|this, _: &SelectToDocumentStart, _, cx| {
                this.edit(cx, |s, cx| s.move_to_document_edge(false, true, cx))
            }))
            .on_action(cx.listener(|this, _: &SelectToDocumentEnd, _, cx| {
                this.edit(cx, |s, cx| s.move_to_document_edge(true, true, cx))
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .child(surface)
            .when(!quiet, |this| this.children(self.overlays(head, window, cx)))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .bottom_0()
                    .w(Scrollbar::width())
                    .child(Scrollbar::vertical(&self.list).viewport_from_layout()),
            );
        let editor = self.block_actions(editor, cx);
        let editor = self.format_actions(editor, cx);
        let editor = self.key_actions(editor, cx);
        let editor = self.crossing_actions(editor, cx);
        let editor = self.clipboard_actions(editor, cx);
        let editor = self.file_drop_actions(editor, cx);
        let editor = self.line_actions(editor, cx);
        // The search bar sits beside the text, not inside it, so that
        // keys typed in it are not also the editor's.
        let bar = match self.link_bar(cx) {
            Some(bar) => Some(bar.into_any_element()),
            None => self.find_bar(cx).map(IntoElement::into_any_element),
        };
        div().relative().w_full().when(!grows, |this| this.h_full()).child(editor).children(bar)
    }
}

impl EditorView {
    /// What is drawn over the rows: menus, bars, and lines of drags.
    fn overlays(
        &self,
        head: Option<Head>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut out = Vec::new();
        out.extend(self.render_focused_text(head, window, cx));
        out.extend(self.render_menu(window, cx).map(IntoElement::into_any_element));
        out.extend(self.render_block_menu(window, cx).map(IntoElement::into_any_element));
        out.extend(self.render_drop_line(cx).map(IntoElement::into_any_element));
        out.extend(self.state.read(cx).announcement().map(|said| said.render().into_any_element()));
        out.extend(self.render_table_bars().into_iter().map(IntoElement::into_any_element));
        out.extend(self.render_table_chrome(cx).into_iter().map(IntoElement::into_any_element));
        out.extend(self.render_table_drags(cx).into_iter().map(IntoElement::into_any_element));
        out.extend(self.render_column_drag(cx).into_iter().map(IntoElement::into_any_element));
        out.extend(self.render_format_toolbar(window, cx).map(IntoElement::into_any_element));
        out
    }

    pub(crate) fn edit(
        &mut self,
        cx: &mut Context<Self>,
        run: impl FnOnce(&mut EditorState, &mut Context<EditorState>),
    ) {
        self.state.update(cx, run);
    }
}
