// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The row of a block an app's view draws: the calls behind the guard,
//! and the row around what it returns. A press on the row of a block
//! without text selects the block; in a block with text the editor
//! places the caret, as in any text.

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use editor_model::{Block, BlockId, BlockKind, Document, Selection};
use ui::component::{ActiveTheme as _, Theme};
use ui::{
    AnyElement, App, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement as _,
    MouseButton, ParentElement as _, SharedString, Styled as _, WeakEntity, Window, div,
};

use crate::embeds::{is_unchosen, view_kind};
use crate::extend::{BlockCx, BlockHandle, BlockSelection, BlockView, BlockViews, Frame};
use crate::guard::{Fault, Guard};
use crate::host::Hosted;
use crate::state::{EditorEvent, EditorState};
use crate::unknown::is_selected;
use crate::view::EditorView;

/// An editor's block views and its guard. The guard outlives the
/// documents the editor loads, until the views are given again.
#[derive(Default)]
pub(crate) struct Custom {
    pub(crate) views: BlockViews,
    pub(crate) guard: Rc<RefCell<Guard>>,
    /// The app's host, if it gave one (B29).
    pub host: Option<Hosted>,
    /// The app's keys.
    pub(crate) keys: crate::app_keys::AppKeys,
    /// Uploads under way and the images the host gave.
    pub(crate) media: Rc<RefCell<crate::media::Media>>,
}

impl Custom {
    /// Starts a frame of `doc` and gives what its rows share.
    pub fn frame(&self, doc: &Document, view: WeakEntity<EditorView>) -> CustomRows {
        self.guard.borrow_mut().begin_frame(doc);
        let mut rows = CustomRows::new(self.views.clone(), self.guard.clone());
        rows.view = Some(view);
        rows.host = self.host.clone();
        rows.media = self.media.clone();
        rows
    }
}

impl EditorView {
    /// Draws blocks of an app's types with `views`, and starts a new
    /// record of faults.
    pub fn set_views(&mut self, views: BlockViews, cx: &mut Context<Self>) {
        let guard = Rc::new(RefCell::new(Guard::new(views.keep_slow)));
        let keys = std::mem::take(&mut self.custom.keys);
        // The host's faults go to the new record.
        let view = cx.weak_entity();
        let host = self.custom.host.take().map(|host| host.attach(&guard, view, cx));
        let media = self.custom.media.clone();
        self.custom = Custom { views, guard, host, keys, media };
        self.drop_synced();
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

    /// Asks the open block menu's block for its view's rows, once per
    /// opening, before the frame is drawn.
    pub(crate) fn ask_block_menu_items(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (doc, block) = {
            let state = self.state.read(cx);
            // A read-only editor shows no rows of a view (B24).
            let open = state.block_menu().filter(|_| !state.is_read_only());
            let Some(menu) = open.filter(|menu| menu.items.is_none()) else {
                return;
            };
            (state.snapshot(), menu.block)
        };
        let Some(block) = doc.get(block).cloned() else { return };
        let rows = CustomRows::new(self.custom.views.clone(), self.custom.guard.clone());
        let items = rows.menu(&doc, &block, &self.state, &self.focus, window, cx);
        self.state.update(cx, |state, _| state.set_block_menu_items(items));
    }

    /// How many marks of blocks around it block `id`'s row drew in the
    /// last frame: the frames of blocks around it, its own included,
    /// and the backgrounds of the callouts it is inside.
    pub fn frame_marks(&self, id: BlockId) -> usize {
        self.frame.borrow().marks.get(&id).copied().unwrap_or(0)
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
    /// Each block's own frame, asked of its view once a frame.
    frames: RefCell<std::collections::HashMap<BlockId, Frame>>,
    /// The view the rows are drawn by, which holds the host.
    pub view: Option<WeakEntity<EditorView>>,
    pub host: Option<Hosted>,
    pub media: Rc<RefCell<crate::media::Media>>,
}

impl CustomRows {
    pub fn new(views: BlockViews, guard: Rc<RefCell<Guard>>) -> Self {
        let frames = RefCell::default();
        let (host, media) = (None, Rc::default());
        Self { views, guard, theme: RefCell::new(None), frames, view: None, host, media }
    }

    fn theme(&self, cx: &App) -> Rc<Theme> {
        self.theme.borrow_mut().get_or_insert_with(|| Rc::new(cx.theme().clone())).clone()
    }

    /// Whether `block` has a view, called or not.
    pub fn has_view(&self, block: &Block) -> bool {
        self.views.get(&view_kind(block)).is_some()
    }

    /// Whether `block` is drawn by a view: its type has one, and it is
    /// neither suspended nor faulted on this block.
    pub fn draws(&self, block: &Block) -> bool {
        let kind = view_kind(block);
        self.views.get(&kind).is_some()
            && !is_unchosen(block)
            && self.guard.borrow().shows(&kind, block.id)
    }

    /// Calls `call` on `block`'s view behind the guard, timed, with a
    /// [`BlockCx`] holding `text`. `None` when the block has no view,
    /// is not shown, or the call panicked; the guard has recorded the
    /// fault then.
    #[allow(clippy::too_many_arguments)]
    fn call<R>(
        &self,
        doc: &Document,
        block: &Block,
        text: Option<AnyElement>,
        state: &Entity<EditorState>,
        focus: &FocusHandle,
        window: &mut Window,
        cx: &mut App,
        call: impl FnOnce(&dyn BlockView, &BlockCx<'_>, &mut Window, &mut App) -> R,
    ) -> Option<(R, Option<AnyElement>)> {
        if !self.draws(block) {
            return None;
        }
        let kind = view_kind(block);
        let view = self.views.get(&kind)?.clone();
        let theme = self.theme(cx);
        let (preset, selection) = {
            let state = state.read(cx);
            (state.preset(), selection_of(doc, state.selection(), block.id))
        };
        let touched = selection != BlockSelection::None;
        let block_cx = BlockCx {
            block: doc.block_ref(block.id)?,
            doc,
            selection,
            focused: touched && focus.contains_focused(window, cx),
            preset,
            theme: &theme,
            depth: doc.depth(block.id).saturating_sub(1),
            handle: BlockHandle { id: block.id, state: state.downgrade(), focus: focus.clone() },
            guard: &self.guard,
            host: self.host.as_ref(),
            text: RefCell::new(text),
        };
        let start = self.views.clock.now();
        let done = catch_unwind(AssertUnwindSafe(|| call(&*view, &block_cx, window, cx)));
        let took = self.views.clock.now().saturating_sub(start);
        let mut guard = self.guard.borrow_mut();
        match done {
            Ok(out) => {
                guard.timed(&kind, took);
                Some((out, block_cx.text.take()))
            }
            Err(_) => {
                guard.panicked(&kind, block.id, doc.rev(block.id));
                None
            }
        }
    }

    /// The element `block`'s view returns, in its row, with `text`, the
    /// element of its own text, where the view placed it or under what
    /// it returned. `None` when the view is not called or panicked; the
    /// row is drawn some other way then.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &self,
        doc: &Document,
        block: &Block,
        key: u64,
        text: Option<AnyElement>,
        state: &Entity<EditorState>,
        focus: &FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let has_text = text.is_some();
        let drawn = self.call(doc, block, text, state, focus, window, cx, |view, block, w, cx| {
            view.render(block, w, cx)
        });
        if drawn.is_some() {
            self.guard.borrow_mut().drawn(block.id);
        }
        self.send_faults(state, cx);
        let (element, unplaced) = drawn?;
        let element = match unplaced {
            Some(text) => div().flex().flex_col().child(element).child(text).into_any_element(),
            None => element,
        };
        Some(row(element, block, key, has_text, state, focus))
    }

    /// The rows `block`'s view gives its menu; none when it has no view
    /// or the call panicked.
    pub fn menu(
        &self,
        doc: &Document,
        block: &Block,
        state: &Entity<EditorState>,
        focus: &FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<crate::extend::MenuItem> {
        let call = |view: &dyn BlockView, block: &BlockCx<'_>, _: &mut Window, _: &mut App| {
            view.menu(block)
        };
        let items = self.call(doc, block, None, state, focus, window, cx, call);
        self.send_faults(state, cx);
        items.map(|(items, _)| items).unwrap_or_default()
    }

    /// What an empty block of `block`'s type says, from its view.
    pub fn hint(
        &self,
        doc: &Document,
        block: &Block,
        state: &Entity<EditorState>,
        focus: &FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<SharedString> {
        let call = |view: &dyn BlockView, block: &BlockCx<'_>, _: &mut Window, _: &mut App| {
            view.hint(block)
        };
        let hint = self.call(doc, block, None, state, focus, window, cx, call);
        self.send_faults(state, cx);
        hint?.0.filter(|hint| !hint.is_empty())
    }

    /// The frames that `block`'s row is drawn in: its own and its
    /// ancestors', each with the depth of the block that gives it, the
    /// outermost first.
    pub fn frames(
        &self,
        doc: &Document,
        block: &Block,
        state: &Entity<EditorState>,
        focus: &FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<(usize, bool, Frame)> {
        if self.views.is_empty() {
            return Vec::new();
        }
        let mut frames = Vec::new();
        let mut at = Some(block.id);
        while let Some(id) = at {
            let call = |view: &dyn BlockView, block: &BlockCx<'_>, _: &mut Window, _: &mut App| {
                view.frame(block)
            };
            let known = self.frames.borrow().get(&id).cloned();
            let frame = known.unwrap_or_else(|| {
                let asked = doc.get(id).and_then(|framed| {
                    self.call(doc, framed, None, state, focus, window, cx, call)
                });
                let frame = asked.map(|(frame, _)| frame).unwrap_or_default();
                self.frames.borrow_mut().insert(id, frame.clone());
                frame
            });
            if frame != Frame::None {
                let rtl = crate::direction::starts_right(doc, id, cx);
                frames.push((doc.depth(id).saturating_sub(1), rtl, frame));
            }
            at = doc.parent(id);
        }
        self.send_faults(state, cx);
        frames.reverse();
        frames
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

/// How the selection meets block `id`: its text when the whole
/// selection is in it, the block when it is selected or a selection
/// crosses it.
fn selection_of(doc: &Document, selection: &Selection, id: BlockId) -> BlockSelection {
    if let Selection::Text { anchor, head } = selection
        && anchor.block == id
        && head.block == id
    {
        let (a, b) = (anchor.offset, head.offset);
        return BlockSelection::Text(a.min(b)..a.max(b));
    }
    match is_selected(doc, selection, id) {
        true => BlockSelection::Block,
        false => BlockSelection::None,
    }
}

/// The row around a view's element: as wide as it is given, clipped.
/// A press on the row of a block without text selects the block.
fn row(
    element: AnyElement,
    block: &Block,
    key: u64,
    has_text: bool,
    state: &Entity<EditorState>,
    focus: &FocusHandle,
) -> AnyElement {
    let (id, state, focus) = (block.id, state.clone(), focus.clone());
    let row = div()
        .id(("custom-block", key as usize))
        .w_full()
        .min_w_0()
        .overflow_hidden()
        .child(element);
    if has_text {
        return row.into_any_element();
    }
    row.on_mouse_down(MouseButton::Left, move |_, window, cx| {
        cx.stop_propagation();
        window.focus(&focus, cx);
        state.update(cx, |state, cx| state.select(editor_model::Selection::Blocks(vec![id]), cx));
    })
    .into_any_element()
}

/// What frames put on a row: a bar or a fill from where the text of the
/// block giving each starts, `gutter` from the row's start plus `indent`
/// for each level of its depth, behind the row's own content.
pub(crate) fn frame_marks(
    frames: &[(usize, bool, Frame)],
    gutter: ui::Pixels,
    indent: ui::Pixels,
    cx: &App,
) -> Vec<AnyElement> {
    let radius = cx.theme().radius;
    frames
        .iter()
        .filter_map(|(depth, rtl, frame)| {
            let start = gutter + indent * *depth as f32;
            let mark = div().absolute().top_0().bottom_0();
            let mark = if *rtl { mark.right(start) } else { mark.left(start) };
            Some(match frame {
                Frame::Bar(name) => {
                    let color = crate::colors::text_color(name, cx)?;
                    mark.w_1().rounded(radius).bg(color).into_any_element()
                }
                Frame::Fill(name) => {
                    let fill = crate::colors::background_color(name, cx)?;
                    let mark = if *rtl { mark.left_0() } else { mark.right_0() };
                    mark.bg(fill).into_any_element()
                }
                _ => return None,
            })
        })
        .collect()
}
