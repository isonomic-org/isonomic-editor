// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An app's own block views (B24): how a block of an app's type is
//! drawn. A view gets a read-only [`BlockCx`] for the call and returns
//! an element; it never mutates the document, and edits only through a
//! [`BlockHandle`] from its event handlers. A type with text places
//! the element of its text, [`BlockCx::text`], in what it draws; the
//! editor edits that text as in any block.

use std::any::TypeId;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::ops::Range;
use std::rc::Rc;

use editor_model::{
    Block, BlockId, BlockKind, BlockRef, Document, Intent, Op, PropValue, Selection, Transaction,
};
use ui::component::Theme;
use ui::{AnyElement, App, AppContext as _, Entity, FocusHandle, SharedString, WeakEntity, Window};

pub use crate::app_keys::{AppKeys, KeyError, KeySpec, MOST_KEYS};
pub use editor_commands::{
    BlockCommand, CommandCx, CommandError, Commands, Edit, InputRule, MOST_PREFIX_BYTES, MOST_RULES,
};

pub use crate::calendar::{Calendar, FixedCalendar, SystemCalendar};
pub use crate::embeds::{EmbedCx, EmbedHandle, EmbedView, embed_entry, embed_view};
use crate::guard::Guard;
pub use crate::guard::{
    Clock, Fault, FaultKind, ManualClock, RENDER_BUDGET, RENDER_STRIKE, STRIKES_TO_SUSPEND,
    SystemClock,
};
use crate::preset::Preset;
use crate::state::EditorState;

/// How a block of an app's type is drawn. A panic in `render` is
/// caught; one raised later, while the element it returned is laid
/// out, painted or handles an event, is not guaranteed to be, and a
/// build that aborts on panic cannot be guarded at all.
pub trait BlockView: 'static {
    /// The block's row. Called for rows in view, each frame; it must
    /// be cheap (B27) and draw with the theme's tokens only.
    fn render(&self, block: &BlockCx<'_>, window: &mut Window, cx: &mut App) -> AnyElement;

    /// What an empty block of a type with text says while the caret is
    /// in it. Not part of the document.
    fn hint(&self, _block: &BlockCx<'_>) -> Option<SharedString> {
        None
    }

    /// Rows the block's menu shows for it, between the types to turn
    /// it into and the editor's own rows. At most [`MOST_MENU_ITEMS`]
    /// are shown. Asked when the menu opens.
    fn menu(&self, _block: &BlockCx<'_>) -> Vec<MenuItem> {
        Vec::new()
    }

    /// The decoration that joins the block's row and the rows of every
    /// block under it.
    fn frame(&self, _block: &BlockCx<'_>) -> Frame {
        Frame::None
    }
}

/// The most block menu rows a view gives (B27); the rest are not shown.
pub const MOST_MENU_ITEMS: usize = 32;

/// A row of a block's menu that a view gives: it runs the app's command
/// `command` with `args`, with the block as its target.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MenuItem {
    pub title: SharedString,
    pub command: String,
    pub args: PropValue,
    /// A row not enabled is shown muted and does nothing. A row whose
    /// command is not registered or says it cannot run is not enabled
    /// either.
    pub enabled: bool,
    /// Shown with a check mark, for a setting that is on.
    pub checked: bool,
}

impl MenuItem {
    /// An enabled, unchecked row with no arguments.
    pub fn new(title: impl Into<SharedString>, command: impl Into<String>) -> Self {
        let (title, command) = (title.into(), command.into());
        Self { title, command, args: PropValue::Null, enabled: true, checked: false }
    }

    pub fn args(mut self, args: impl Into<PropValue>) -> Self {
        self.args = args.into();
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }
}

/// A decoration across a block and its descendants' rows, in one of
/// the theme colors the block menu's backgrounds offer
/// (`editor_blocks::BACKGROUNDS`). A color name the editor does not
/// know draws nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Frame {
    #[default]
    None,
    /// A bar down the left of the rows, where the block's text starts.
    Bar(SharedString),
    /// The rows' background, from where the block's text starts.
    Fill(SharedString),
}

/// How the selection meets a block.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum BlockSelection {
    /// It does not.
    None,
    /// The block is selected whole, or a text selection crosses it.
    Block,
    /// A text selection inside the block's own text, or the caret
    /// there (an empty range): UTF-8 byte offsets.
    Text(Range<usize>),
}

/// What a view gets for one call: the block in this frame's snapshot
/// and what is around it. Read-only; it lives for the call.
pub struct BlockCx<'a> {
    pub(crate) block: BlockRef<'a>,
    pub(crate) doc: &'a Document,
    pub(crate) selection: BlockSelection,
    pub(crate) focused: bool,
    pub(crate) preset: Preset,
    pub(crate) theme: &'a Theme,
    pub(crate) depth: usize,
    pub(crate) handle: BlockHandle,
    pub(crate) guard: &'a RefCell<Guard>,
    pub(crate) host: Option<&'a crate::host::Hosted>,
    /// The element of the block's own text, until the view takes it.
    pub(crate) text: RefCell<Option<AnyElement>>,
}

impl<'a> BlockCx<'a> {
    pub fn id(&self) -> BlockId {
        self.block.block().id
    }

    /// The block as stored. Its properties are not migrated: read them
    /// with [`BlockCx::prop`].
    pub fn block(&self) -> &'a Block {
        self.block.block()
    }

    /// The property `name`, read as [`BlockRef::prop`] reads it: the
    /// stored value when it fits, otherwise the default.
    pub fn prop(&self, name: &str) -> Option<&PropValue> {
        self.block.prop(name)
    }

    /// The snapshot, to read children and neighbours.
    pub fn document(&self) -> &'a Document {
        self.doc
    }

    pub fn selection(&self) -> &BlockSelection {
        &self.selection
    }

    /// The editor has the keyboard and the selection takes this block
    /// in.
    pub fn is_focused(&self) -> bool {
        self.focused
    }

    /// Whether every edit is refused.
    pub fn is_read_only(&self) -> bool {
        self.preset == Preset::ReadOnly
    }

    pub fn mode(&self) -> Preset {
        self.preset
    }

    /// The tokens to draw with.
    pub fn theme(&self) -> &'a Theme {
        self.theme
    }

    /// The nesting level: zero for a block at the top.
    pub fn depth(&self) -> usize {
        self.depth
    }

    /// The element of the block's own text, to place once anywhere in
    /// what the view returns. Caret, selection, input methods, marks,
    /// undo and paste work in it with no code in the view. `None` for a
    /// type without text, and after the first call; text the view does
    /// not place is drawn under what it returns.
    pub fn text(&self) -> Option<AnyElement> {
        self.text.borrow_mut().take()
    }

    /// The editor's host (B29), as an opaque handle: whether the app
    /// gave one. A block that needs files or links keeps its own clone
    /// of the app's `Host`.
    pub fn host(&self) -> Option<&'a crate::host::Hosted> {
        self.host
    }

    /// A handle to edit the block from event handlers.
    pub fn handle(&self) -> BlockHandle {
        self.handle.clone()
    }

    /// The view's own state for this block, made on first use. It is
    /// never saved, synced or undone, and is dropped when the block
    /// leaves the document.
    pub fn state<T: Default + 'static>(&self, cx: &mut App) -> Entity<T> {
        let (id, ty) = (self.id(), TypeId::of::<T>());
        let kept = self.guard.borrow().state(id, ty).and_then(|any| any.downcast::<T>().ok());
        if let Some(entity) = kept {
            return entity;
        }
        let entity = cx.new(|_| T::default());
        self.guard.borrow_mut().keep_state(id, ty, entity.clone().into());
        entity
    }
}

/// A block's ID and a weak reference to its editor, for a view's event
/// handlers to edit it later. Every edit goes through the store as one
/// transaction and one undo step.
#[derive(Clone)]
pub struct BlockHandle {
    pub(crate) id: BlockId,
    pub(crate) state: WeakEntity<EditorState>,
    pub(crate) focus: FocusHandle,
}

impl fmt::Debug for BlockHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BlockHandle").field("id", &self.id).finish()
    }
}

impl BlockHandle {
    pub fn id(&self) -> BlockId {
        self.id
    }

    /// Sets property `name` to `value`. `false`, with nothing changed,
    /// when the block or its editor is gone, the editor is read-only,
    /// or the store refuses the transaction.
    pub fn set_prop(&self, cx: &mut App, name: &str, value: impl Into<PropValue>) -> bool {
        self.write(cx, name, Some(value.into()))
    }

    /// Clears property `name`, which then reads as its default. `false`
    /// as for [`BlockHandle::set_prop`].
    pub fn clear_prop(&self, cx: &mut App, name: &str) -> bool {
        self.write(cx, name, None)
    }

    fn write(&self, cx: &mut App, name: &str, value: Option<PropValue>) -> bool {
        // The editor's own keys, such as `$version`, are not the view's.
        if editor_model::names::is_reserved_key(name) {
            return false;
        }
        let Some(state) = self.state.upgrade() else { return false };
        let id = self.id;
        state.update(cx, |state, cx| {
            if state.is_read_only() || !state.snapshot().contains(id) {
                return false;
            }
            let op = Op::SetProp { id, key: name.to_owned(), value };
            state.apply(Transaction::new(Intent::Command).op(op), cx)
        })
    }

    /// Applies the edit `make` returns, as one transaction and one undo
    /// step. It gets a [`CommandCx`] of this moment whose target is this
    /// block, and new IDs from it for blocks it inserts. `false`, with
    /// nothing changed, when the block or its editor is gone, the
    /// editor is read-only, `make` returns `None` or an empty edit or
    /// panics, or the store refuses it.
    pub fn edit(
        &self,
        cx: &mut App,
        make: impl FnOnce(&mut CommandCx<'_>) -> Option<Edit>,
    ) -> bool {
        let Some(state) = self.state.upgrade() else { return false };
        let id = self.id;
        state.update(cx, |state, cx| {
            state.snapshot().contains(id) && state.apply_edit(Some(id), make, cx)
        })
    }

    /// As [`BlockHandle::edit`], but one undo step with the edits
    /// before it through any handle of this block with the same `key`,
    /// when no other local change came between: for a slider being
    /// dragged, or a field written through on each keystroke.
    pub fn edit_grouped(
        &self,
        cx: &mut App,
        key: &str,
        make: impl FnOnce(&mut CommandCx<'_>) -> Option<Edit>,
    ) -> bool {
        let Some(state) = self.state.upgrade() else { return false };
        let id = self.id;
        state.update(cx, |state, cx| {
            state.snapshot().contains(id) && state.apply_grouped(id, key, make, cx)
        })
    }

    /// As [`BlockHandle::edit`], but no undo step of its own (B26): for
    /// what the person did not do by hand, such as an upload that
    /// finished. Undo passes over it; undoing the step that made the
    /// block removes the block with what was settled into it. It edits
    /// only this block and what is under it, and clears redo.
    pub fn settle(
        &self,
        cx: &mut App,
        make: impl FnOnce(&mut CommandCx<'_>) -> Option<Edit>,
    ) -> bool {
        let Some(state) = self.state.upgrade() else { return false };
        let id = self.id;
        state.update(cx, |state, cx| state.settle_edit(id, make, cx))
    }

    /// Runs the app's command `name` with `args` on this block, as its
    /// menu row would. `false` as for [`EditorState::run_command`].
    pub fn run(&self, cx: &mut App, name: &str, args: impl Into<PropValue>) -> bool {
        let Some(state) = self.state.upgrade() else { return false };
        let (id, args) = (self.id, args.into());
        state.update(cx, |state, cx| state.run_command(name, &args, Some(id), cx))
    }

    /// Selects the block whole. `false` when it is gone.
    pub fn select(&self, cx: &mut App) -> bool {
        let Some(state) = self.state.upgrade() else { return false };
        let id = self.id;
        state.update(cx, |state, cx| {
            let here = state.snapshot().contains(id);
            if here {
                state.select(Selection::Blocks(vec![id]), cx);
            }
            here
        })
    }

    /// Gives the editor the keyboard.
    pub fn focus_editor(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus, cx);
    }
}

/// The views of an app's block types, with the clock their calls are
/// timed by. Made once and shared by every editor given it; cheap to
/// clone. Not `Send`, as views are not.
#[derive(Clone)]
pub struct BlockViews {
    views: Rc<HashMap<BlockKind, Rc<dyn BlockView>>>,
    pub(crate) clock: Rc<dyn Clock>,
    pub(crate) keep_slow: bool,
    /// Where today's date is read, for the dates the mention menu offers.
    pub(crate) calendar: Rc<dyn crate::calendar::Calendar>,
}

impl Default for BlockViews {
    fn default() -> Self {
        Self::new(Vec::new(), Rc::new(SystemClock::default()), false)
    }
}

impl fmt::Debug for BlockViews {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut kinds: Vec<&str> = self.views.keys().map(BlockKind::as_str).collect();
        kinds.sort_unstable();
        f.debug_struct("BlockViews")
            .field("types", &kinds)
            .field("keep_slow", &self.keep_slow)
            .finish()
    }
}

impl BlockViews {
    /// `views` by type, timed by `clock`. With `keep_slow`, a slow
    /// view is counted but never suspended; a view that panics always
    /// is, after three panics. A type given twice keeps the last view.
    pub fn new(
        views: Vec<(BlockKind, Rc<dyn BlockView>)>,
        clock: Rc<dyn Clock>,
        keep_slow: bool,
    ) -> Self {
        let calendar = Rc::new(crate::calendar::SystemCalendar);
        Self { views: Rc::new(views.into_iter().collect()), clock, keep_slow, calendar }
    }

    /// The same views, reading today's date from `calendar`.
    pub fn with_calendar(mut self, calendar: Rc<dyn crate::calendar::Calendar>) -> Self {
        self.calendar = calendar;
        self
    }

    /// The view of type `kind`, if it has one.
    pub fn get(&self, kind: &BlockKind) -> Option<&Rc<dyn BlockView>> {
        self.views.get(kind)
    }

    pub fn is_empty(&self) -> bool {
        self.views.is_empty()
    }
}
