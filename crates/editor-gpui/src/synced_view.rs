// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Synced blocks in the view (B53): each is drawn by an editor view of
//! its own, over the one state of its shared document, inside the
//! page's row. The keyboard is in one of them at a time; the caret goes
//! in and out at the edges with the arrows.

use std::collections::HashMap;

use editor_commands as cmd;
use editor_model::{BlockId, Position, Selection, Synced, kinds};
use ui::{
    App, AppContext as _, Context, Div, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, Pixels, Stateful, WeakEntity, Window, point,
};

use crate::actions::*;
use crate::state::EditorState;
use crate::synced::{SharedStatus, Stepped, Stop};
use crate::view::EditorView;

/// A view's synced blocks, and the page it is in when it draws one.
#[derive(Default)]
pub(crate) struct SyncedViews {
    placed: HashMap<BlockId, Placed>,
    page: Option<Page>,
    /// The ask for a new shared document (`synced_edits.rs`).
    pub(crate) making: Option<ui::Task<()>>,
}

/// The view of one synced block.
struct Placed {
    shared: String,
    view: Entity<EditorView>,
    focus: FocusHandle,
}

/// The page a synced block's view is in.
struct Page {
    view: WeakEntity<EditorView>,
    block: BlockId,
    list: ui::ListState,
}

impl EditorView {
    /// The view that draws synced block `block`'s shared document, once
    /// it is open.
    pub fn synced_view(&self, block: BlockId) -> Option<&Entity<EditorView>> {
        self.synced.placed.get(&block).map(|placed| &placed.view)
    }

    /// The view of `block`, while it shows shared document `shared`.
    pub(crate) fn placed_view(&self, block: BlockId, shared: &str) -> Option<&Entity<EditorView>> {
        let placed = self.synced.placed.get(&block)?;
        (placed.shared == shared).then_some(&placed.view)
    }

    /// The page's list, for a view inside a synced block to bring its
    /// caret into view.
    pub(crate) fn page_list(&self) -> Option<ui::ListState> {
        self.synced.page.as_ref().map(|page| page.list.clone())
    }

    /// Whether this view is one of a synced block without the keyboard.
    /// Another block may show the same state, so its selection and menus
    /// are drawn only where the keyboard is.
    pub(crate) fn is_quiet(&self, window: &Window, cx: &App) -> bool {
        self.synced.page.is_some() && !self.focus.contains_focused(window, cx)
    }

    /// Forgets the synced blocks' views; they are made again as their
    /// rows are drawn.
    pub(crate) fn drop_synced(&mut self) {
        self.synced.placed.clear();
    }

    /// Drops the views of synced blocks that are gone.
    pub(crate) fn prune_synced(&mut self, cx: &App) {
        if !self.synced.placed.is_empty() {
            let doc = self.state.read(cx).snapshot();
            self.synced.placed.retain(|id, _| doc.contains(*id));
        }
    }

    /// Readies synced block `block`, which is being drawn: asks the host
    /// for its shared document once, and makes its view when that is
    /// open.
    pub(crate) fn show_synced(&mut self, block: BlockId, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let Some(shared) = state.shared_of(block) else { return };
        if self.placed_view(block, &shared).is_some() {
            return;
        }
        match state.shared_status(&shared) {
            SharedStatus::Open => self.place_synced(block, shared, cx),
            SharedStatus::Closed => self.open_synced(shared, cx),
            _ => {}
        }
    }

    fn open_synced(&mut self, shared: String, cx: &mut Context<Self>) {
        let Some(host) = self.custom.host.clone() else { return };
        let given = host.shared_open(&shared, cx);
        let (state, id) = (self.state.downgrade(), shared.clone());
        let specs = self.state.read(cx).specs.clone();
        let task = cx.spawn(async move |_, cx| {
            let opened = match given.await {
                Some(given) => cx.update(|cx| EditorState::read_shared(specs, given, cx)).await,
                None => None,
            };
            let _ = state.update(cx, |state, cx| state.opened_shared(id, opened, cx));
        });
        self.state.update(cx, |state, cx| {
            state.opening_shared(shared, task);
            cx.notify();
        });
    }

    fn place_synced(&mut self, block: BlockId, shared: String, cx: &mut Context<Self>) {
        let Some(state) = self.state.read(cx).shared(&shared).cloned() else { return };
        let page = Page { view: cx.weak_entity(), block, list: self.list.clone() };
        let (views, keys) = (self.custom.views.clone(), self.custom.keys.clone());
        let host = self.custom.host.clone();
        let view = cx.new(|cx| {
            let mut view = EditorView::new(state, cx);
            view.synced.page = Some(page);
            view.set_views(views, cx);
            view.set_keys(keys);
            view.set_host(host, cx);
            view
        });
        let focus = view.focus_handle(cx);
        self.synced.placed.insert(block, Placed { shared, view, focus });
        cx.notify();
    }

    /// Gives the keyboard to the document the caret is in: a synced
    /// block's, or the page.
    pub fn focus_text(&self, window: &mut Window, cx: &mut App) {
        let inside = self.state.read(cx).inside_synced();
        let placed = inside.and_then(|block| self.synced.placed.get(&block));
        window.focus(placed.map_or(&self.focus, |placed| &placed.focus), cx);
    }

    /// The one synced block that is selected, if just one block is.
    pub(crate) fn selected_synced(&self, cx: &App) -> Option<BlockId> {
        let state = self.state.read(cx);
        let Selection::Blocks(blocks) = state.selection() else { return None };
        let [id] = blocks[..] else { return None };
        state.snapshot().get(id).filter(|block| block.kind.is(kinds::SYNCED)).map(|block| block.id)
    }

    /// Whether the keyboard is inside synced block `block`.
    pub fn synced_has_focus(&self, block: BlockId, window: &Window, cx: &App) -> bool {
        self.synced.placed.get(&block).is_some_and(|at| at.focus.contains_focused(window, cx))
    }

    /// Enter with a synced block selected puts the caret in it. `false`
    /// when none is, or it is not open.
    pub(crate) fn enter_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.selected_synced(cx).is_some_and(|id| self.enter_synced(id, true, None, window, cx))
    }

    /// Puts the caret in synced block `block`: at its start going
    /// `forward`, at its end going back, at `x` on that line when given.
    pub(crate) fn enter_synced(
        &mut self,
        block: BlockId,
        forward: bool,
        x: Option<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(placed) = self.synced.placed.get(&block) else { return false };
        let (view, focus) = (placed.view.clone(), placed.focus.clone());
        view.update(cx, |view, cx| {
            let state = view.state.read(cx);
            match state.next_stop(&state.snapshot(), None, forward) {
                Some(stop) => view.stop_at(stop, forward, x, window, cx),
                None => false,
            }
        });
        self.state.update(cx, |state, cx| state.enter_shared(block, cx));
        window.focus(&focus, cx);
        true
    }

    /// Puts the caret in what it met going `forward`.
    fn stop_at(
        &mut self,
        stop: Stop,
        forward: bool,
        x: Option<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let to = match stop {
            Stop::Text(id) => {
                let at = x.and_then(|x| self.on_edge_line(id, forward, x, cx));
                let end = || if forward { 0 } else { self.state.read(cx).text_of(id).len() };
                let at = at.unwrap_or_else(|| Position::new(id, end()));
                Some(Selection::Text { anchor: at, head: at })
            }
            Stop::Table(id) => {
                let toward = if forward { cmd::Toward::Right } else { cmd::Toward::Left };
                cmd::table_enter(&self.state.read(cx).snapshot(), id, toward)
            }
            Stop::Synced(id) => {
                if self.enter_synced(id, forward, x, window, cx) {
                    return true;
                }
                Some(Selection::Blocks(vec![id]))
            }
        };
        let Some(to) = to else { return false };
        self.state.update(cx, |state, cx| state.select(to, cx));
        true
    }

    /// The position at `x` on the first line of a drawn block, or its
    /// last going back.
    fn on_edge_line(&self, id: BlockId, first: bool, x: Pixels, cx: &App) -> Option<Position> {
        let aim = {
            let frame = self.frame.borrow();
            let leaf = frame.leaves.get(&self.keys.borrow().get(id)?)?;
            let (bounds, half) = (leaf.bounds(), leaf.line_height() * 0.5);
            point(x, if first { bounds.origin.y + half } else { bounds.bottom() - half })
        };
        self.position_at(aim, cx).filter(|at| at.block == id)
    }

    /// The caret left synced block `block`: puts it in what is next going
    /// `forward`, or selects the block when `whole` or nothing is.
    fn left_synced(
        &mut self,
        block: BlockId,
        (forward, whole): (bool, bool),
        x: Option<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.state.update(cx, |state, cx| state.leave_shared(cx));
        window.focus(&self.focus, cx);
        let state = self.state.read(cx);
        let stop = match whole {
            true => None,
            false => state.next_stop(&state.snapshot(), Some(block), forward),
        };
        if !stop.is_some_and(|stop| self.stop_at(stop, forward, x, window, cx)) {
            self.state.update(cx, |state, cx| state.select(Selection::Blocks(vec![block]), cx));
        }
        cx.notify();
    }

    /// Goes out of the synced block this view draws. `false` when it
    /// draws none.
    fn leave_page(
        &mut self,
        way: (bool, bool),
        x: Option<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(page) = &self.synced.page else { return false };
        let (view, block) = (page.view.clone(), page.block);
        view.update(cx, |page, cx| page.left_synced(block, way, x, window, cx)).is_ok()
    }

    /// A drag of text that left the synced block by its top or bottom
    /// selects the block. `true` when it did.
    pub(crate) fn drag_out(
        &mut self,
        at: ui::Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.synced.page.is_none() || !self.dragging {
            return false;
        }
        let (view, slack) = (self.list.viewport_bounds(), window.line_height() * 0.5);
        if at.y >= view.origin.y - slack && at.y <= view.bottom() + slack {
            return false;
        }
        self.end_drag();
        self.leave_page((true, true), None, window, cx)
    }

    /// Moves the caret or the selection by `act`, going into and out of
    /// synced blocks at their edges. `up_down` is whether it moves by
    /// lines.
    fn cross(
        &mut self,
        (forward, extend, up_down): (bool, bool, bool),
        window: &mut Window,
        cx: &mut Context<Self>,
        act: impl FnOnce(&mut Self, &mut Context<Self>),
    ) {
        if self.keys_are_a_menus(cx) {
            return act(self, cx);
        }
        // Left and Right are ways on the screen: which way they read on is
        // for the text the caret leaves.
        let out = if up_down { None } else { self.way_out(forward, cx) };
        let forward = out.unwrap_or(forward);
        let edge = match (extend, up_down) {
            (true, _) => None,
            (false, true) => self.line_ahead(forward, cx),
            (false, false) => out.and_then(|_| Some((self.caret_block(cx)?, None))),
        };
        if let Some((block, x)) = edge {
            let state = self.state.read(cx);
            match state.next_stop(&state.snapshot(), Some(block), forward) {
                Some(Stop::Synced(id)) if self.enter_synced(id, forward, x, window, cx) => return,
                None if self.leave_page((forward, false), x, window, cx) => return,
                _ => {}
            }
        }
        let before = self.state.read(cx).selection().clone();
        act(self, cx);
        // Nothing further that way in this document.
        if self.synced.page.is_some() && *self.state.read(cx).selection() == before {
            let whole = extend || matches!(before, Selection::Blocks(_));
            self.leave_page((forward, whole), None, window, cx);
        }
    }

    /// The block the caret is in, when that is the selection.
    fn caret_block(&self, cx: &App) -> Option<BlockId> {
        let selection = self.state.read(cx).selection();
        selection.head().filter(|_| selection.is_caret()).map(|head| head.block)
    }

    /// The block whose text a caret moving by lines is about to leave, and
    /// where across the row it is.
    fn line_ahead(&self, forward: bool, cx: &App) -> Option<(BlockId, Option<Pixels>)> {
        let block = self.caret_block(cx)?;
        let at = self.head_point(cx)?;
        let frame = self.frame.borrow();
        let leaf = frame.leaves.get(&self.keys.borrow().get(block)?)?;
        let line = leaf.line_height();
        let last = match forward {
            true => at.y + line * 1.5 >= leaf.bounds().bottom(),
            false => at.y - line * 0.5 < leaf.bounds().origin.y,
        };
        last.then_some((block, Some(at.x)))
    }

    /// Whether the arrows are a menu's or the toolbar's now.
    fn keys_are_a_menus(&self, cx: &App) -> bool {
        let state = self.state.read(cx);
        let frame = self.frame.borrow();
        state.mention_shown()
            || state.insert_menu().is_some()
            || state.block_menu().is_some()
            || frame.palette_focus.is_some()
            || frame.toolbar_focus.is_some()
    }

    /// Escape: what it does in this document, or with nothing left to do
    /// there, out to the synced block.
    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let done = self.synced.page.is_some()
            && matches!(state.selection(), Selection::Blocks(_))
            && !self.keys_are_a_menus(cx)
            && state.found().is_none()
            && !self.grabbing;
        if done {
            self.leave_page((true, true), None, window, cx);
        } else {
            self.cancel(cx);
        }
    }

    /// Undoes or redoes the next step in the page's one order, and takes
    /// the keyboard to where it was.
    fn step(&mut self, redo: bool, window: &mut Window, cx: &mut Context<Self>) {
        let page = self.synced.page.as_ref().map(|page| page.view.clone());
        match page {
            Some(page) => {
                let _ = page.update(cx, |page, cx| page.step_page(redo, window, cx));
            }
            None => self.step_page(redo, window, cx),
        }
    }

    fn step_page(&mut self, redo: bool, window: &mut Window, cx: &mut Context<Self>) {
        let inside = self.state.read(cx).inside_synced();
        match self.state.update(cx, |state, cx| state.step(redo, cx)) {
            None => {}
            Some(Stepped::Page) => window.focus(&self.focus, cx),
            Some(Stepped::Shared(id)) => {
                let shows = |block: &BlockId| {
                    self.synced.placed.get(block).is_some_and(|placed| placed.shared == id)
                };
                if inside.as_ref().is_some_and(shows) {
                    return;
                }
                let doc = self.state.read(cx).snapshot();
                let Some(block) = doc.flat().into_iter().find(shows) else { return };
                let focus = self.synced.placed[&block].focus.clone();
                self.state.update(cx, |state, cx| state.enter_shared(block, cx));
                window.focus(&focus, cx);
            }
        }
    }

    /// Answers the keys that may cross the edge of a synced block.
    pub(crate) fn crossing_actions(
        &self,
        element: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        element
            .on_action(cx.listener(|this, _: &Undo, window, cx| this.step(false, window, cx)))
            .on_action(cx.listener(|this, _: &Redo, window, cx| this.step(true, window, cx)))
            .on_action(cx.listener(|this, _: &Cancel, window, cx| this.escape(window, cx)))
            .on_action(cx.listener(|this, _: &MoveLeft, window, cx| {
                this.cross((false, false, false), window, cx, |this, cx| this.left_right(false, cx))
            }))
            .on_action(cx.listener(|this, _: &MoveRight, window, cx| {
                this.cross((true, false, false), window, cx, |this, cx| this.left_right(true, cx))
            }))
            .on_action(cx.listener(|this, _: &SelectLeft, window, cx| {
                this.cross((false, true, false), window, cx, |this, cx| {
                    this.move_on_screen(false, true, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &SelectRight, window, cx| {
                this.cross((true, true, false), window, cx, |this, cx| {
                    this.move_on_screen(true, true, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &MoveUp, window, cx| {
                this.cross((false, false, true), window, cx, |this, cx| {
                    this.move_or_step_menu(false, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &MoveDown, window, cx| {
                this.cross((true, false, true), window, cx, |this, cx| {
                    this.move_or_step_menu(true, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &SelectUp, window, cx| {
                this.cross((false, true, true), window, cx, |this, cx| {
                    this.move_vertically(false, true, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &SelectDown, window, cx| {
                this.cross((true, true, true), window, cx, |this, cx| {
                    this.move_vertically(true, true, cx)
                })
            }))
    }
}

/// What `block` keeps of its shared document, as lines of plain text.
pub(crate) fn kept_lines(doc: &editor_model::Document, block: BlockId) -> Vec<String> {
    if doc.block_ref(block).and_then(Synced::of).is_none_or(|kept| kept.fallback.is_empty()) {
        return Vec::new();
    }
    let kept = editor_formats::read_fallback(doc, block);
    let text = kept.map(|kept| editor_formats::to_plain_text(&kept)).unwrap_or_default();
    text.lines().map(str::to_owned).collect()
}
