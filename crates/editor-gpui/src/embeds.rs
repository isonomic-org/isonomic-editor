// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Embed blocks (B50): something another engine holds, shown in the
//! document. The app registers a view per engine; the editor draws what
//! it returns in the row, hands it the keyboard and takes it back. The
//! row of an embed nothing draws is in `embed_rows`.

use std::rc::Rc;

use editor_blocks::{EMBED_GROUP, MenuEntry};
use editor_commands::{self as cmd, Edit};
use editor_model::{
    Block, BlockId, BlockKind, Document, Embed, PropValue, Selection, embed, kinds,
};
use ui::component::Theme;
use ui::prelude::FluentBuilder as _;
use ui::{
    AnyElement, App, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement as _,
    KeyDownEvent, MouseButton, ParentElement as _, Styled as _, Window, div,
};

use crate::extend::{BlockCx, BlockHandle, BlockSelection, BlockView};
use crate::state::EditorState;
use crate::view::EditorView;

/// How an engine draws its embeds. Guarded as a block's view is (B27),
/// by engine: one that panics or is too slow falls back to the embed's
/// card while the others go on. Its faults, and `resume`, name it
/// `embed/` and the engine, as `embed/grid`.
pub trait EmbedView: 'static {
    /// What is shown in the row, for rows in view, each frame. It is
    /// given the row's width, and its height when the block sets one.
    /// Draws with the theme's tokens only.
    fn render(&self, embed: &EmbedCx<'_>, window: &mut Window, cx: &mut App) -> AnyElement;

    /// What takes the keyboard when a person goes into the embed, by
    /// Enter while it is selected or by a click in it. None leaves the
    /// keyboard with the editor.
    fn focus(
        &self,
        _embed: &EmbedCx<'_>,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Option<FocusHandle> {
        None
    }
}

/// What an [`EmbedView`] gets for one call. Read-only; it lives for the
/// call.
pub struct EmbedCx<'a> {
    embed: &'a Embed,
    block: &'a BlockCx<'a>,
}

impl EmbedCx<'_> {
    /// What the block says: its reference, title, fallback and height.
    pub fn embed(&self) -> &Embed {
        self.embed
    }

    pub fn reference(&self) -> &str {
        &self.embed.reference
    }

    pub fn id(&self) -> BlockId {
        self.block.id()
    }

    /// Whether the document cannot be changed. The view then lets
    /// nothing be changed in what it shows either.
    pub fn is_read_only(&self) -> bool {
        self.block.is_read_only()
    }

    /// Whether the selection takes the block in.
    pub fn is_selected(&self) -> bool {
        *self.block.selection() != BlockSelection::None
    }

    pub fn theme(&self) -> &Theme {
        self.block.theme()
    }

    /// The view's own state for this block, as [`BlockCx::state`]: where
    /// the engine's own view of the reference is kept between frames.
    pub fn state<T: Default + 'static>(&self, cx: &mut App) -> Entity<T> {
        self.block.state(cx)
    }

    /// A handle to change the block from event handlers.
    pub fn handle(&self) -> EmbedHandle {
        EmbedHandle { block: self.block.handle() }
    }
}

/// An embed's block, for its view's event handlers and background work.
/// Not to be used during a draw.
#[derive(Clone, Debug)]
pub struct EmbedHandle {
    block: BlockHandle,
}

impl EmbedHandle {
    pub fn id(&self) -> BlockId {
        self.block.id()
    }

    /// Writes what stands for the embed where it is not drawn, cut to
    /// the limits, with no undo step: call it when what is embedded has
    /// changed. `false` when nothing was written: both are as they were,
    /// the editor is read-only, or the block is gone.
    pub fn describe(&self, cx: &mut App, title: &str, fallback: &str) -> bool {
        let id = self.id();
        self.block.settle(cx, |edit| {
            let old = Embed::of(edit.document().block_ref(id)?)?;
            let new = old.clone().title(title).fallback(fallback);
            changed(id, &old, &new)
        })
    }

    /// Makes the embed `rows` rows of text tall, or as tall as its view
    /// with zero, as one undo step.
    pub fn set_rows(&self, cx: &mut App, rows: u16) -> bool {
        self.block.set_prop(cx, embed::HEIGHT, i64::from(rows.min(embed::MOST_ROWS)))
    }

    /// Gives the keyboard back to the editor with the block selected, as
    /// Escape does.
    pub fn leave(&self, window: &mut Window, cx: &mut App) {
        self.block.select(cx);
        self.block.focus_editor(window, cx);
    }
}

/// The edit that turns what block `id` says from `old` into `new`;
/// `None` when they are the same.
fn changed(id: BlockId, old: &Embed, new: &Embed) -> Option<Edit> {
    let (old, new) = (old.to_props(), new.to_props());
    let mut edit = Edit::new();
    for name in [embed::REFERENCE, embed::TITLE, embed::FALLBACK, embed::HEIGHT] {
        edit = match (old.get(name), new.get(name)) {
            (a, b) if a == b => edit,
            (_, Some(value)) => edit.set_prop(id, name, value.clone()),
            (_, None) => edit.clear_prop(id, name),
        };
    }
    (!edit.is_empty()).then_some(edit)
}

/// The name an engine's view is kept and guarded by.
fn view_name(engine: &str) -> BlockKind {
    BlockKind::new(&format!("{}/{engine}", kinds::EMBED))
}

/// The name `block`'s view is kept and guarded by: its type's, or for an
/// embed its engine's.
pub(crate) fn view_kind(block: &Block) -> BlockKind {
    if !block.kind.is(kinds::EMBED) {
        return block.kind.clone();
    }
    let engine = block.props.get(embed::ENGINE).and_then(PropValue::as_text).unwrap_or_default();
    view_name(engine)
}

/// Whether `block` is an embed or a button with nothing chosen for it
/// yet.
pub(crate) fn is_unchosen(block: &Block) -> bool {
    let empty =
        |name| block.props.get(name).and_then(PropValue::as_text).unwrap_or_default().is_empty();
    match block.kind.as_str() {
        kinds::EMBED => empty(embed::REFERENCE),
        kinds::BUTTON => empty(editor_model::button::ACTION),
        _ => false,
    }
}

/// An engine's view, as the views of an app are kept.
pub fn embed_view(engine: &str, view: Rc<dyn EmbedView>) -> (BlockKind, Rc<dyn BlockView>) {
    (view_name(engine), Rc::new(Drawn(view)))
}

/// The insert menu's row for embeds of `engine`.
pub fn embed_entry(engine: &str, title: &'static str) -> MenuEntry {
    MenuEntry::new(title, &["embed"], kinds::EMBED)
        .props(Embed::new(engine, "").to_props())
        .group(EMBED_GROUP)
}

/// What has the keyboard in an embed's row: the row's own handle, which
/// what the view returns is inside, and what the view gave.
#[derive(Default)]
pub(crate) struct EmbedFocus {
    outer: Option<FocusHandle>,
    inner: Option<FocusHandle>,
}

/// Draws an embed with its engine's view.
struct Drawn(Rc<dyn EmbedView>);

impl BlockView for Drawn {
    fn render(&self, block: &BlockCx<'_>, window: &mut Window, cx: &mut App) -> AnyElement {
        let Some(embed) = Embed::of(block.block.clone()) else { return div().into_any_element() };
        let given = EmbedCx { embed: &embed, block };
        let element = self.0.render(&given, window, cx);
        let inner = self.0.focus(&given, window, cx);
        let focus = block.state::<EmbedFocus>(cx);
        let outer = focus.update(cx, |focus, cx| {
            focus.inner = inner.clone();
            focus.outer.get_or_insert_with(|| cx.focus_handle()).clone()
        });
        let theme = block.theme();
        let border = if given.is_selected() { theme.ring } else { theme.border };
        let handle = given.handle();
        let chosen = handle.block.clone();
        let mut row = div()
            .id("embed")
            .key_context(crate::actions::EMBED_CONTEXT)
            .track_focus(&outer)
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .rounded(theme.radius)
            .border_1()
            .border_color(border)
            .when(embed.rows > 0, |row| row.h(window.line_height() * f32::from(embed.rows)))
            // Escape that nothing inside took gives the keyboard back.
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let stroke = &event.keystroke;
                if stroke.key == "escape" && !stroke.modifiers.modified() {
                    cx.stop_propagation();
                    handle.leave(window, cx);
                }
            })
            // Before what is inside hears it, so that a press anywhere in
            // the embed selects its block.
            .capture_any_mouse_down({
                let chosen = chosen.clone();
                move |_, _, cx| {
                    chosen.select(cx);
                }
            })
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                if outer.contains_focused(window, cx) && !outer.is_focused(window) {
                    // Something inside took the keyboard itself.
                    return;
                }
                match &inner {
                    Some(inner) => window.focus(inner, cx),
                    None => chosen.focus_editor(window, cx),
                }
            });
        // The editor's keys do not act in here (`KEYS_CONTEXT`), and an
        // action sent without a key, as from an app's menu, is not for
        // the document either: Backspace must not delete the block.
        crate::actions::each_action(|action| {
            let element = std::mem::replace(&mut row, div().id("embed"));
            row = element.on_boxed_action(action, |_, _, _| {});
        });
        row.child(element).into_any_element()
    }
}

impl EditorState {
    /// Puts `embed` in at the selection (`editor_commands::insert_embed`).
    /// `false`, with nothing changed, when it is refused, or the editor is
    /// read-only or compact.
    pub fn insert_embed(&mut self, embed: &Embed, cx: &mut Context<Self>) -> bool {
        let doc = self.snapshot();
        let tx = cmd::insert_embed(&doc, &self.selection, embed, self.store.ids());
        self.run(tx.filter(|tx| self.offers_tx(tx)), cx)
    }

    /// Settles what the host chose into embed `block`, while nothing else
    /// was chosen for it. Its engine stays as it is.
    fn choose_embed(&mut self, block: BlockId, chosen: Embed, cx: &mut Context<Self>) -> bool {
        self.settle_edit(
            block,
            |edit| {
                let doc: &Document = edit.document();
                let old = Embed::of(doc.block_ref(block)?)?;
                let mut new = chosen;
                new.engine.clone_from(&old.engine);
                let fits = old.reference.is_empty() && !new.reference.is_empty() && new.fits();
                fits.then(|| changed(block, &old, &new)).flatten()
            },
            cx,
        )
    }
}

impl EditorView {
    /// Whether the keyboard is inside the embed of block `id`.
    pub fn embed_has_focus(&self, id: BlockId, window: &Window, cx: &App) -> bool {
        self.embed_focus(id, cx).0.is_some_and(|outer| outer.contains_focused(window, cx))
    }

    fn embed_focus(&self, id: BlockId, cx: &App) -> (Option<FocusHandle>, Option<FocusHandle>) {
        let kept = self.custom.guard.borrow().state(id, std::any::TypeId::of::<EmbedFocus>());
        let focus = kept.and_then(|any| any.downcast::<EmbedFocus>().ok());
        focus.map_or((None, None), |focus| {
            let focus = focus.read(cx);
            (focus.outer.clone(), focus.inner.clone())
        })
    }

    /// The one embed that is selected, if just one block is.
    pub(crate) fn selected_embed(&self, cx: &App) -> Option<BlockId> {
        let state = self.state.read(cx);
        let Selection::Blocks(blocks) = state.selection() else { return None };
        let [id] = blocks[..] else { return None };
        state.snapshot().get(id).filter(|block| block.kind.is(kinds::EMBED)).map(|block| block.id)
    }

    /// Enter with an embed selected: gives the keyboard to its view, or
    /// opens the one nothing draws. `false` when no embed is selected.
    pub(crate) fn enter_embed(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.selected_embed(cx) else { return false };
        if self.drawn_by_view(id) {
            if let (_, Some(inner)) = self.embed_focus(id, cx) {
                window.focus(&inner, cx);
                cx.notify();
            }
            return true;
        }
        let doc = self.state.read(cx).snapshot();
        let Some(block) = doc.get(id) else { return true };
        if is_unchosen(block) {
            self.pick_embed(id, cx);
        } else if let (Some(host), Some(embed)) =
            (self.custom.host.clone(), doc.block_ref(id).and_then(Embed::of))
        {
            host.open_embed(&embed, cx);
        }
        true
    }

    /// Asks the host what embed `block`, which shows nothing yet, is to
    /// show, and settles the answer into it. `false` with no host, in a
    /// read-only editor, or when it was asked already.
    pub fn pick_embed(&mut self, block: BlockId, cx: &mut Context<Self>) -> bool {
        let Some(host) = self.custom.host.clone() else { return false };
        let engine = {
            let state = self.state.read(cx);
            let doc = state.snapshot();
            let empty = doc.get(block).is_some_and(is_unchosen) && !state.is_read_only();
            doc.block_ref(block).filter(|_| empty).and_then(Embed::of).map(|embed| embed.engine)
        };
        let Some(engine) = engine else { return false };
        if self.custom.media.borrow().embeds.contains_key(&block) {
            return false;
        }
        let chosen = host.pick_embed(&engine, cx);
        let task = cx.spawn(async move |this, cx| {
            let chosen = chosen.await;
            let _ = this.update(cx, |this, cx| {
                let done = this.custom.media.borrow_mut().embeds.remove(&block);
                if let Some(chosen) = chosen {
                    this.state.update(cx, |state, cx| state.choose_embed(block, chosen, cx));
                }
                cx.notify();
                drop(done);
            });
        });
        self.custom.media.borrow_mut().embeds.insert(block, task);
        true
    }
}
