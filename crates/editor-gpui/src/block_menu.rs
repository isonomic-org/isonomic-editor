// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The block handle and the block menu. A handle shows beside the row
//! under the pointer; pressing it selects the block and opens a menu
//! that turns the block into another type, duplicates, moves or
//! deletes it, or copies a link to it.

use editor_blocks::{MenuEntry, search_menu, standard, standard_registry};
use editor_commands as cmd;
use editor_model::{BlockId, BlockKind, ContentKind, Selection};
use ui::base::PressableExt as _;
use ui::component::{
    ActiveTheme as _, Icon, IconName, PressTintExt as _, Sizable as _, ThemeStyled as _,
};
use ui::prelude::FluentBuilder as _;
use ui::{
    AnyElement, App, Bounds, ClipboardItem, Context, Entity, InteractiveElement as _,
    IntoElement as _, MouseButton, ParentElement as _, Pixels, Point, Styled as _, Window,
    anchored, canvas, deferred, div, rems,
};

use crate::state::EditorState;
use crate::view::EditorView;

/// The narrowest the menu is drawn, in rems.
const MENU_REMS: f32 = 14.;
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
}

/// A link to a block: its ID as a fragment, `#block-` and 32 hex
/// digits. A host with an address for the document puts that before it.
pub fn block_link(block: BlockId) -> String {
    format!("#block-{block}")
}

/// The types a block that holds text can be turned into: those of
/// the insert menu's entries that hold text too.
pub fn turn_into_entries() -> Vec<MenuEntry> {
    let registry = standard_registry();
    search_menu(&standard(), "")
        .into_iter()
        .filter(|entry| registry.content(&BlockKind::new(entry.kind)) != ContentKind::None)
        .collect()
}

/// The block menu's rows, in order, for a block that holds text or
/// one that does not: the types to turn it into, then what can be done
/// to any block.
pub fn block_menu_rows(holds_text: bool) -> Vec<(&'static str, BlockAction)> {
    let turn = turn_into_entries().into_iter().enumerate();
    let turn =
        turn.filter(|_| holds_text).map(|(at, entry)| (entry.title, BlockAction::TurnInto(at)));
    turn.chain([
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
        let kind = self.snapshot().get(menu.block).map(|block| block.kind.clone());
        let registry = standard_registry();
        block_menu_rows(kind.is_some_and(|kind| registry.content(&kind) != ContentKind::None))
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
                let Some(entry) = turn_into_entries().into_iter().nth(index) else { return false };
                cmd::convert_block(&doc, &selection, entry.kind, &entry.props)
            }
            BlockAction::Duplicate => cmd::duplicate_blocks(&doc, &selection, self.store.ids()),
            BlockAction::MoveUp => cmd::move_up(&doc, &selection),
            BlockAction::MoveDown => cmd::move_down(&doc, &selection),
            BlockAction::Delete => cmd::delete_selection(&doc, &selection),
            // Changes nothing in the document; the view writes the link.
            BlockAction::CopyLink => None,
        };
        self.run(tx, cx)
    }
}

/// The handle beside a row: hidden until the row is hovered, or while
/// its menu is open. Pressing it opens the block menu.
pub(crate) fn handle(
    id: BlockId,
    key: u64,
    shown: bool,
    state: &Entity<EditorState>,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let state = state.clone();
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
        .pressable(true)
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
        .on_mouse_down(MouseButton::Left, move |event, _, cx| {
            cx.stop_propagation();
            let at = event.position;
            state.update(cx, |state, cx| state.open_block_menu(id, at, cx));
        })
        .into_any_element()
}

/// A row wrapped so that its handle shows while it is hovered.
pub(crate) fn row_with_handle(
    row: AnyElement,
    handle: AnyElement,
    indent: Pixels,
    window: &Window,
) -> AnyElement {
    let gutter = window.rem_size() * GUTTER_REMS;
    div()
        .group(ROW_GROUP)
        .relative()
        .pl(indent + gutter)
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
    pub(crate) fn render_block_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.block_menu_drawn.set(None);
        let drawn = self.block_menu_drawn.clone();
        let state = self.state.read(cx);
        let menu = state.block_menu()?.clone();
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
            .py_1()
            .flex()
            .flex_col();
        for (index, (title, action)) in rows.into_iter().enumerate() {
            if index == 0 && turns > 0 {
                list = list.child(heading("Turn into"));
            }
            if index == turns {
                list = list.child(heading("Block"));
            }
            list = list.child(row(index, title, action, cx));
        }
        let list = list
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.state.update(cx, |state, cx| state.close_block_menu(cx));
            }))
            .child(
                // Notes where the menu ended up, for tests and for hosts.
                canvas(move |bounds, _, _| drawn.set(Some(bounds)), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            );
        let floating = anchored().position(menu.at).snap_to_window().child(list);
        Some(deferred(floating).into_any_element())
    }
}
