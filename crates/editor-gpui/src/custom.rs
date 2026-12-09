// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The row of a block an app's view draws: the call behind the guard,
//! and the row around what it returns. A press on the row selects the
//! block, as for any block without text.

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use editor_model::{Block, BlockId, BlockKind, ContentKind, Document};
use ui::component::{ActiveTheme as _, Theme};
use ui::{
    AnyElement, App, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement as _,
    MouseButton, ParentElement as _, Styled as _, WeakEntity, Window, div,
};

use crate::extend::{BlockCx, BlockHandle, BlockSelection, BlockViews};
use crate::guard::{Fault, Guard};
use crate::host::Hosted;
use crate::state::{EditorEvent, EditorState};
use crate::unknown::is_selected;
use crate::view::EditorView;

/// An editor's block views and its guard. The guard outlives the
/// documents the editor loads, until the views are given again.
#[derive(Default)]
pub(crate) struct Custom {
    views: BlockViews,
    guard: Rc<RefCell<Guard>>,
    /// The app's host, if it gave one (B29).
    pub host: Option<Hosted>,
}

impl Custom {
    /// Starts a frame of `doc` and gives what its rows share.
    pub fn frame(&self, doc: &Document, view: WeakEntity<EditorView>) -> CustomRows {
        self.guard.borrow_mut().begin_frame(doc);
        let mut rows = CustomRows::new(self.views.clone(), self.guard.clone());
        rows.view = Some(view);
        rows
    }
}

impl EditorView {
    /// Draws blocks of an app's types with `views`, and starts a new
    /// record of faults.
    pub fn set_views(&mut self, views: BlockViews, cx: &mut Context<Self>) {
        let guard = Rc::new(RefCell::new(Guard::new(views.keep_slow)));
        self.custom = Custom { views, guard, host: self.custom.host.take() };
        cx.notify();
    }

    /// The faults of the views so far, one per type and kind of fault.
    pub fn faults(&self) -> Vec<Fault> {
        self.custom.guard.borrow().faults().to_vec()
    }

    /// Whether blocks of `kind` are drawn as unknown blocks because its
    /// view faulted.
    pub fn is_suspended(&self, kind: &BlockKind) -> bool {
        self.custom.guard.borrow().is_suspended(kind)
    }

    /// Lets `kind`'s view draw its blocks again, also those whose call
    /// panicked. `true` when the type was suspended.
    pub fn resume(&mut self, kind: &BlockKind, cx: &mut Context<Self>) -> bool {
        let was = self.custom.guard.borrow_mut().resume(kind);
        cx.notify();
        was
    }

    /// Whether block `id` was drawn by its type's view in the last
    /// frame, not as an unknown block.
    pub fn drawn_by_view(&self, id: BlockId) -> bool {
        self.custom.guard.borrow().drew(id)
    }
}

/// What a frame's custom rows share.
pub(crate) struct CustomRows {
    pub views: BlockViews,
    pub guard: Rc<RefCell<Guard>>,
    /// The theme, copied on the first custom row of the frame.
    pub theme: RefCell<Option<Rc<Theme>>>,
    /// The view the rows are drawn by, which holds the host.
    pub view: Option<WeakEntity<EditorView>>,
}

impl CustomRows {
    pub fn new(views: BlockViews, guard: Rc<RefCell<Guard>>) -> Self {
        Self { views, guard, theme: RefCell::new(None), view: None }
    }

    fn theme(&self, cx: &App) -> Rc<Theme> {
        self.theme.borrow_mut().get_or_insert_with(|| Rc::new(cx.theme().clone())).clone()
    }

    /// Whether `block` is drawn by a view: its type has one, has no
    /// text, and is neither suspended nor faulted on this block.
    pub fn draws(&self, doc: &Document, block: &Block) -> bool {
        self.views.get(&block.kind).is_some()
            && doc.registry().content(&block.kind) == ContentKind::None
            && self.guard.borrow().shows(block)
    }

    /// The element `block`'s view returns, or `None` when the call
    /// panicked; the guard has recorded the fault then.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &self,
        doc: &Document,
        block: &Block,
        key: u64,
        state: &Entity<EditorState>,
        focus: &FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let view = self.views.get(&block.kind)?.clone();
        let theme = self.theme(cx);
        let (preset, selection) = {
            let state = state.read(cx);
            (state.preset(), is_selected(doc, state.selection(), block.id))
        };
        let block_cx = BlockCx {
            block: doc.block_ref(block.id)?,
            doc,
            selection: if selection { BlockSelection::Block } else { BlockSelection::None },
            focused: selection && focus.contains_focused(window, cx),
            preset,
            theme: &theme,
            depth: doc.depth(block.id).saturating_sub(1),
            handle: BlockHandle { id: block.id, state: state.downgrade(), focus: focus.clone() },
            guard: &self.guard,
        };
        let start = self.views.clock.now();
        let drawn = catch_unwind(AssertUnwindSafe(|| view.render(&block_cx, window, cx)));
        let took = self.views.clock.now().saturating_sub(start);
        let element = {
            let mut guard = self.guard.borrow_mut();
            match drawn {
                Ok(element) => {
                    guard.timed(&block.kind, took);
                    guard.drawn(block.id);
                    Some(element)
                }
                Err(_) => {
                    guard.panicked(block, doc.rev(block.id));
                    None
                }
            }
        };
        self.send_faults(state, cx);
        Some(row(element?, block, key, state, focus))
    }

    /// Tells the editor's subscribers of faults recorded for the first
    /// time, after the frame.
    fn send_faults(&self, state: &Entity<EditorState>, cx: &mut App) {
        let fresh = self.guard.borrow_mut().take_fresh();
        if fresh.is_empty() {
            return;
        }
        let state = state.downgrade();
        cx.defer(move |cx| {
            let Some(state) = state.upgrade() else { return };
            state.update(cx, |_, cx| {
                for fault in fresh {
                    cx.emit(EditorEvent::Faulted(fault));
                }
            });
        });
    }
}

/// The row around a view's element: as wide as it is given, clipped,
/// and a press selects the block.
fn row(
    element: AnyElement,
    block: &Block,
    key: u64,
    state: &Entity<EditorState>,
    focus: &FocusHandle,
) -> AnyElement {
    let (id, state, focus) = (block.id, state.clone(), focus.clone());
    div()
        .id(("custom-block", key as usize))
        .w_full()
        .min_w_0()
        .overflow_hidden()
        .child(element)
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            window.focus(&focus, cx);
            state.update(cx, |state, cx| {
                state.select(editor_model::Selection::Blocks(vec![id]), cx)
            });
        })
        .into_any_element()
}
