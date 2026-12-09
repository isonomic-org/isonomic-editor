// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The block handle and the block menu. A handle shows beside the row
//! under the pointer; pressing it selects the block and opens a menu
//! that turns the block into another type, duplicates, moves or
//! deletes it, or copies a link to it.

use editor_blocks::{BACKGROUND_TUNE, BACKGROUNDS, MenuEntry, Specs};
use editor_commands as cmd;
use editor_model::{BlockId, BlockKind, ContentKind, PropValue, Registry, Selection};
use ui::base::PressableExt as _;
use ui::component::scroll::ScrollableElement as _;
use ui::component::{
    ActiveTheme as _, Icon, IconName, PressTintExt as _, Sizable as _, ThemeStyled as _,
};
use ui::prelude::FluentBuilder as _;
use ui::{
    AnyElement, App, Bounds, ClipboardItem, Context, Entity, FocusHandle, InteractiveElement as _,
    IntoElement as _, MouseButton, ParentElement as _, Pixels, Point, Styled as _, Window,
    anchored, canvas, deferred, div, rems,
};

use crate::state::EditorState;
use crate::surface::SharedFrame;
use crate::view::EditorView;

/// The narrowest the menu is drawn, in rems.
const MENU_REMS: f32 = 14.;
/// How much of the window's height the menu leaves free, in rems.
const MENU_MARGIN_REMS: f32 = 1.;
/// The least height the menu is held to, in rems, however near the
/// window's bottom it opens.
const MENU_LEAST_REMS: f32 = 12.;
/// The width of the space left of every row where its handle shows.
pub(crate) const GUTTER_REMS: f32 = 1.5;
/// The group every row belongs to, so its handle shows on hover.
const ROW_GROUP: &str = "editor-row";

/// The open block menu: the block it acts on and where it was opened.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockMenu {
    pub block: BlockId,
    pub at: Point<Pixels>,
    /// The row Up and Down have moved to, which Enter does; none until
    /// a key moves.
    pub selected: Option<usize>,
}

/// What a row of the block menu does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockAction {
    /// Turns the block into the type of this entry of
    /// [`turn_into_entries`].
    TurnInto(usize),
    Duplicate,
    MoveUp,
    MoveDown,
    Delete,
    /// Puts a link to the block on the clipboard: see [`block_link`].
    CopyLink,
    /// Sets the block's background to this of
    /// [`editor_blocks::BACKGROUNDS`], or clears it.
    Background(Option<usize>),
}

/// The names the block menu gives the backgrounds, in the order of
/// [`editor_blocks::BACKGROUNDS`].
const BACKGROUND_TITLES: [&str; 6] = ["Red", "Yellow", "Green", "Blue", "Magenta", "Cyan"];

/// A link to a block: its ID as a fragment, `#block-` and 32 hex
/// digits. A host with an address for the document puts that before it.
pub fn block_link(block: BlockId) -> String {
    format!("#block-{block}")
}

/// The block a link points at, when it is a link to a block: `#block-`
/// and 32 hex digits, with or without an address before it.
pub fn linked_block(link: &str) -> Option<BlockId> {
    let (_, id) = link.trim().rsplit_once("#block-")?;
    (id.len() == 32).then(|| id.parse().ok()).flatten()
}

impl EditorState {
    /// Follows a link to a block of this document: opens the toggles
    /// around the block and puts the caret at its start, or selects it
    /// when it has no text. `false`, changing nothing, when the link is
    /// not to a block here; a host may then open it itself.
    pub fn follow_block_link(&mut self, link: &str, cx: &mut Context<Self>) -> bool {
        let doc = self.snapshot();
        let Some(id) = linked_block(link).filter(|id| doc.contains(*id)) else { return false };
        if doc.get(id).is_some_and(|block| block.content.has_text()) {
            self.go_to_block(id, cx);
        } else {
            let mut at = doc.parent(id);
            while let Some(parent) = at {
                self.set_collapsed(parent, false, cx);
                at = doc.parent(parent);
            }
            self.select(Selection::Blocks(vec![id]), cx);
        }
        true
    }
}

/// The types a block that holds text can be turned into: those of
/// the insert menu's entries that `registry`, the document's own,
/// declares as holding text. A type the document does not know is not
/// offered.
pub fn turn_into_entries(registry: &Registry) -> Vec<MenuEntry> {
    turn_into_entries_of(&Specs::standard(), registry)
}

/// As [`turn_into_entries`], from the insert menu of `specs`.
pub fn turn_into_entries_of(specs: &Specs, registry: &Registry) -> Vec<MenuEntry> {
    let holds_text =
        |kind: &BlockKind| registry.is_known(kind) && registry.content(kind) != ContentKind::None;
    specs.search("").into_iter().filter(|entry| holds_text(&BlockKind::new(entry.kind))).collect()
}

/// The block menu's rows, in order, for a block that holds text or
/// one that does not, in a document of `registry`: the types to turn
/// it into, then what can be done to any block.
pub fn block_menu_rows(registry: &Registry, holds_text: bool) -> Vec<(&'static str, BlockAction)> {
    rows_of(&Specs::standard(), registry, holds_text)
}

fn rows_of(
    specs: &Specs,
    registry: &Registry,
    holds_text: bool,
) -> Vec<(&'static str, BlockAction)> {
    let turn = turn_into_entries_of(specs, registry).into_iter().enumerate();
    let turn =
        turn.filter(|_| holds_text).map(|(at, entry)| (entry.title, BlockAction::TurnInto(at)));
    let backgrounds = std::iter::once(("No background", BlockAction::Background(None)));
    let named = BACKGROUND_TITLES.iter().enumerate();
    let backgrounds =
        backgrounds.chain(named.map(|(at, title)| (*title, BlockAction::Background(Some(at)))));
    turn.chain(backgrounds)
        .chain([
            ("Duplicate", BlockAction::Duplicate),
            ("Move up", BlockAction::MoveUp),
            ("Move down", BlockAction::MoveDown),
            ("Delete", BlockAction::Delete),
            ("Copy link", BlockAction::CopyLink),
        ])
        .collect()
}

impl EditorState {
    pub fn block_menu(&self) -> Option<&BlockMenu> {
        self.block_menu.as_ref()
    }

    /// The rows of the open block menu.
    pub(crate) fn block_menu_rows(&self) -> Vec<(&'static str, BlockAction)> {
        let Some(menu) = &self.block_menu else { return Vec::new() };
        let doc = self.snapshot();
        let registry = doc.registry();
        let kind = doc.get(menu.block).map(|block| &block.kind);
        rows_of(
            &self.specs,
            registry,
            kind.is_some_and(|kind| registry.content(kind) != ContentKind::None),
        )
    }

    /// Moves the open block menu's row down or up by one, round from
    /// the last to the first. The first key picks the first or last.
    pub fn step_block_menu(&mut self, down: bool, cx: &mut Context<Self>) {
        let count = self.block_menu_rows().len();
        let Some(menu) = self.block_menu.as_mut() else { return };
        if count == 0 {
            return;
        }
        menu.selected = Some(match (menu.selected, down) {
            (None, true) => 0,
            (None, false) => count - 1,
            (Some(at), true) => (at + 1) % count,
            (Some(at), false) => (at + count - 1) % count,
        });
        cx.notify();
    }

    /// What the open block menu's moved-to row does, if a key moved.
    pub fn selected_block_action(&self) -> Option<BlockAction> {
        let at = self.block_menu.as_ref()?.selected?;
        self.block_menu_rows().get(at).map(|(_, action)| *action)
    }

    /// Selects a block and opens its menu at `at`.
    pub fn open_block_menu(&mut self, block: BlockId, at: Point<Pixels>, cx: &mut Context<Self>) {
        if !self.snapshot().contains(block) || !self.preset().has_block_menu() {
            return;
        }
        self.menu = None;
        self.select(Selection::Blocks(vec![block]), cx);
        self.block_menu = Some(BlockMenu { block, at, selected: None });
        cx.notify();
    }

    pub fn close_block_menu(&mut self, cx: &mut Context<Self>) {
        if self.block_menu.take().is_some() {
            cx.notify();
        }
    }

    /// Does what a row of the open block menu does, to its block, and
    /// closes the menu.
    pub fn choose_block_action(&mut self, action: BlockAction, cx: &mut Context<Self>) -> bool {
        let Some(menu) = self.block_menu.take() else { return false };
        cx.notify();
        let selection = Selection::Blocks(vec![menu.block]);
        self.select(selection.clone(), cx);
        let doc = self.snapshot();
        let tx = match action {
            BlockAction::TurnInto(index) => {
                let entries = turn_into_entries_of(&self.specs, doc.registry());
                let Some(entry) = entries.into_iter().nth(index) else { return false };
                cmd::convert_block(&doc, &selection, entry.kind, &entry.props)
            }
            BlockAction::Duplicate => cmd::duplicate_blocks(&doc, &selection, self.store.ids()),
            BlockAction::MoveUp => cmd::move_up(&doc, &selection),
            BlockAction::MoveDown => cmd::move_down(&doc, &selection),
            BlockAction::Delete => cmd::delete_selection(&doc, &selection),
            // Changes nothing in the document; the view writes the link.
            BlockAction::CopyLink => None,
            BlockAction::Background(color) => {
                let value = color.and_then(|at| BACKGROUNDS.get(at));
                let value = value.map(|name| PropValue::Text((*name).to_owned()));
                cmd::set_tune(&doc, &selection, BACKGROUND_TUNE, value)
            }
        };
        self.run(tx, cx)
    }
}

/// One background of the block menu: "None", or a letter on that
/// color, ringed when it is the block's or a key moved to it.
fn swatch(
    index: usize,
    color: Option<usize>,
    ringed: bool,
    cx: &mut Context<EditorView>,
) -> AnyElement {
    let theme = cx.theme();
    let (radius, ring, popover) = (theme.radius, theme.ring, theme.popover);
    let fill = color
        .and_then(|at| BACKGROUNDS.get(at))
        .and_then(|name| crate::colors::background_color(name, cx));
    div()
        .id(("block-menu-row", index))
        .px_2()
        .py_1()
        .rounded(radius)
        .border_1()
        .border_color(if ringed { ring } else { popover })
        .when_some(fill, |this, fill| this.bg(fill))
        .pressable(true)
        .press_tint(cx)
        .child(if color.is_some() { "A" } else { "None" })
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.press_block_action(BlockAction::Background(color), cx);
            }),
        )
        .into_any_element()
}

/// The handle beside a row: hidden until the row is hovered, or while
/// its menu is open. Pressing it opens the block menu.
pub(crate) fn handle(
    id: BlockId,
    key: u64,
    shown: bool,
    state: &Entity<EditorState>,
    focus: &FocusHandle,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let grabbing = state.read(cx).block_drag().is_some_and(|drag| drag.moving);
    let (state, focus) = (state.clone(), focus.clone());
    let size = window.rem_size() * GUTTER_REMS;
    let muted = cx.theme().muted_foreground;
    div()
        .id(("block-handle", key as usize))
        .w(size)
        .h_full()
        .flex()
        .justify_center()
        .rounded(cx.theme().radius)
        .text_color(muted)
        .opacity(if shown { 1. } else { 0. })
        .group_hover(ROW_GROUP, |style| style.opacity(1.))
        .grabbable(grabbing)
        .press_tint(cx)
        // How far below the row's top its text starts is not known
        // here, so the grip sits at the top and the whole height of
        // the row presses.
        .child(
            div()
                .h(window.line_height())
                .flex()
                .items_center()
                .child(Icon::new(IconName::EllipsisVertical).small()),
        )
        // A press picks the block up; letting go without moving opens
        // the block menu (see `crate::drag`).
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            cx.stop_propagation();
            window.focus(&focus, cx);
            let at = event.position;
            state.update(cx, |state, cx| state.press_handle(id, at, cx));
        })
        .into_any_element()
}

/// A row wrapped so that its handle shows while it is hovered. Where
/// it is drawn, and where its text starts, go in the frame, for drops.
pub(crate) fn row_with_handle(
    id: BlockId,
    row: AnyElement,
    handle: AnyElement,
    indent: Pixels,
    frame: &SharedFrame,
    window: &Window,
) -> AnyElement {
    let gutter = window.rem_size() * GUTTER_REMS;
    let frame = frame.clone();
    let note = canvas(
        move |bounds, _, _| {
            let text = bounds.origin.x + indent + gutter;
            frame.borrow_mut().rows.insert(id, (bounds, text));
        },
        |_, _, _, _| {},
    );
    div()
        .group(ROW_GROUP)
        .relative()
        .pl(indent + gutter)
        .child(note.absolute().top_0().left_0().size_full())
        .child(div().absolute().top_0().bottom_0().left(indent).child(handle))
        .child(row)
        .into_any_element()
}

impl EditorView {
    /// Where the open block menu was drawn in the last frame.
    pub fn block_menu_bounds(&self) -> Option<Bounds<Pixels>> {
        self.block_menu_drawn.get()
    }

    /// Does what a row of the open block menu does. Copy link puts
    /// [`block_link`] on the clipboard; every other row changes the
    /// document through the state.
    pub fn press_block_action(&mut self, action: BlockAction, cx: &mut Context<Self>) {
        if action == BlockAction::CopyLink
            && let Some(menu) = self.state.read(cx).block_menu()
        {
            cx.write_to_clipboard(ClipboardItem::new_string(block_link(menu.block)));
        }
        self.state.update(cx, |state, cx| state.choose_block_action(action, cx));
    }

    /// The open block menu, floating where its handle was pressed.
    pub(crate) fn render_block_menu(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.block_menu_drawn.set(None);
        let drawn = self.block_menu_drawn.clone();
        let state = self.state.read(cx);
        let menu = state.block_menu()?.clone();
        // The space below where it opens, but never less than a few
        // rows, which the window then moves up to fit.
        let rem = window.rem_size();
        let below = window.viewport_size().height - menu.at.y - rem * MENU_MARGIN_REMS;
        let most = below.max(rem * MENU_LEAST_REMS);
        let rows = state.block_menu_rows();
        let turns = rows.iter().filter(|(_, a)| matches!(a, BlockAction::TurnInto(_))).count();
        let (muted, active) = (cx.theme().muted_foreground, cx.theme().list_active);
        let row = |index: usize, title: &'static str, action, cx: &mut Context<Self>| {
            let on = menu.selected == Some(index);
            div()
                .id(("block-menu-row", index))
                .px_3()
                .py_1()
                .when(on, |this| this.bg(active))
                .pressable(true)
                .when(!on, |this| this.press_tint(cx))
                .child(title)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.press_block_action(action, cx);
                    }),
                )
        };
        let heading =
            |title: &'static str| div().px_3().py_1().text_xs().text_color(muted).child(title);
        let mut list = div()
            .id("block-menu")
            .occlude()
            .popover_style(cx)
            .min_w(rems(MENU_REMS))
            // Never taller than the window: past that its rows scroll.
            .max_h(most)
            .overflow_y_scrollbar()
            .py_1()
            .flex()
            .flex_col();
        let current = state.snapshot().get(menu.block).and_then(|block| {
            let name = block.tunes.get(BACKGROUND_TUNE)?.as_text()?;
            BACKGROUNDS.iter().position(|known| *known == name)
        });
        let mut swatches = Vec::new();
        for (index, (title, action)) in rows.into_iter().enumerate() {
            if index == 0 && turns > 0 {
                list = list.child(heading("Turn into"));
            }
            if let BlockAction::Background(color) = action {
                let on = menu.selected == Some(index);
                swatches.push(swatch(index, color, on || color == current, cx));
                continue;
            }
            if !swatches.is_empty() {
                let strip = div().px_3().py_1().flex().flex_row().gap_1();
                // The block's background, under the block's own heading.
                list = list.child(heading("Block")).child(strip.children(swatches.drain(..)));
            }
            list = list.child(row(index, title, action, cx));
        }
        let list = list
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.state.update(cx, |state, cx| state.close_block_menu(cx));
            }))
            .child(
                // Notes where the menu ended up, for tests and for hosts.
                // Its rows may run past what shows, which is held to
                // `most`.
                canvas(
                    move |mut bounds, _, _| {
                        bounds.size.height = bounds.size.height.min(most);
                        drawn.set(Some(bounds))
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            );
        let floating = anchored().position(menu.at).snap_to_window().child(list);
        Some(deferred(floating).into_any_element())
    }
}
