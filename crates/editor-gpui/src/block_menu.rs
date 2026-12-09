// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The block handle and the block menu. A handle shows beside the row
//! under the pointer; pressing it selects the block and opens a menu
//! that turns the block into another type, duplicates, moves or
//! deletes it, or copies a link to it.

use editor_blocks::{MenuEntry, Specs};
use editor_commands as cmd;
use editor_model::{BlockId, BlockKind, ContentKind, Registry, Selection};
use ui::base::PressableExt as _;
use ui::component::scroll::ScrollableElement as _;
use ui::component::{
    ActiveTheme as _, Icon, IconName, PressTintExt as _, Sizable as _, ThemeStyled as _,
};
use ui::prelude::FluentBuilder as _;
use ui::{
    AnyElement, App, Bounds, ClipboardItem, Context, Entity, FocusHandle, InteractiveElement as _,
    IntoElement as _, MouseButton, ParentElement as _, Pixels, Point, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, anchored, canvas, deferred, div, rems,
};

use crate::block_tunes::Mark;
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
    /// The rows the block's view gave, once asked; `None` before.
    pub items: Option<Vec<crate::extend::MenuItem>>,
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
    /// Sets how the block's text sits in its width to this of
    /// [`editor_blocks::ALIGNMENTS`]; the first, start, clears it.
    Align(usize),
    /// Runs the command of this row its view gave
    /// ([`crate::extend::MenuItem`]) on the block.
    Custom(usize),
}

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
        if doc.edits_text(id) {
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

/// The block menu's rows, in order, for a block that holds text with
/// marks (`holds_text`) or one that holds no text, in a document of
/// `registry`: the types to turn it into, how its text sits in its
/// width, then what can be done to any block. A code block's menu,
/// which has no alignment rows, is not described here.
pub fn block_menu_rows(registry: &Registry, holds_text: bool) -> Vec<(SharedString, BlockAction)> {
    rows_of(&Specs::standard(), registry, holds_text, holds_text, &[])
}

fn rows_of(
    specs: &Specs,
    registry: &Registry,
    holds_text: bool,
    aligns: bool,
    items: &[crate::extend::MenuItem],
) -> Vec<(SharedString, BlockAction)> {
    let turn = turn_into_entries_of(specs, registry).into_iter().enumerate();
    let turn = turn
        .filter(|_| holds_text)
        .map(|(at, entry)| (SharedString::new_static(entry.title), BlockAction::TurnInto(at)));
    // A view's rows go between the types and the editor's own.
    let shown = items.iter().take(crate::extend::MOST_MENU_ITEMS).enumerate();
    let custom = shown.map(|(at, item)| (item.title.clone(), BlockAction::Custom(at)));
    let tunes = crate::block_tunes::tune_rows(aligns);
    let tunes = tunes.map(|(title, action)| (SharedString::new_static(title), action));
    let actions = [
        ("Duplicate", BlockAction::Duplicate),
        ("Move up", BlockAction::MoveUp),
        ("Move down", BlockAction::MoveDown),
        ("Delete", BlockAction::Delete),
        ("Copy link", BlockAction::CopyLink),
    ];
    let actions = actions.map(|(title, action)| (SharedString::new_static(title), action));
    turn.chain(custom).chain(tunes).chain(actions).collect()
}

impl EditorState {
    pub fn block_menu(&self) -> Option<&BlockMenu> {
        self.block_menu.as_ref()
    }

    /// The rows of the open block menu, as it shows them: a view's
    /// rows are there once the menu has been drawn.
    pub fn open_block_menu_rows(&self) -> Vec<(SharedString, BlockAction)> {
        self.block_menu_rows()
    }

    /// The rows of the open block menu.
    pub(crate) fn block_menu_rows(&self) -> Vec<(SharedString, BlockAction)> {
        let Some(menu) = &self.block_menu else { return Vec::new() };
        let doc = self.snapshot();
        let holds_text = doc.edits_text(menu.block);
        let aligns = doc.get(menu.block).is_some_and(crate::block_tunes::aligns);
        let items = menu.items.as_deref().unwrap_or_default();
        rows_of(&self.specs, doc.registry(), holds_text, holds_text && aligns, items)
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
        self.block_menu = Some(BlockMenu { block, at, selected: None, items: None });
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
        if let BlockAction::Custom(at) = action {
            let items = menu.items.unwrap_or_default();
            let Some(item) = items.get(at).filter(|item| item.enabled) else { return false };
            return self.run_command(&item.command, &item.args, Some(menu.block), cx);
        }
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
            BlockAction::Custom(_) => None,
            BlockAction::Background(_) | BlockAction::Align(_) => {
                let Some((tune, value)) = crate::block_tunes::tune_value(action) else {
                    return false;
                };
                cmd::set_tune(&doc, &selection, tune, value)
            }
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
    marks: Vec<AnyElement>,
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
        // Frames of the blocks around it, behind its content.
        .children(marks)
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
        let offset = self.block_menu_scroll.handle.clone();
        let state = self.state.read(cx);
        let scroll = &self.block_menu_scroll;
        let Some(menu) = state.block_menu().cloned() else {
            // The next menu opens at its top.
            scroll.handle.set_offset(Point::default());
            scroll.shown.set(None);
            return None;
        };
        // The space below where it opens, but never less than a few
        // rows, which the window then moves up to fit.
        let rem = window.rem_size();
        let below = window.viewport_size().height - menu.at.y - rem * MENU_MARGIN_REMS;
        let most = below.max(rem * MENU_LEAST_REMS);
        let rows = state.block_menu_rows();
        let turns = rows.iter().filter(|(_, a)| matches!(a, BlockAction::TurnInto(_))).count();
        let (muted, active) = (cx.theme().muted_foreground, cx.theme().list_active);
        let items = menu.items.clone().unwrap_or_default();
        let row = |index: usize, title: SharedString, action, cx: &mut Context<Self>| {
            let on = menu.selected == Some(index);
            let item = match action {
                BlockAction::Custom(at) => items.get(at),
                _ => None,
            };
            let off = item.is_some_and(|item| !item.enabled);
            let title = match item {
                Some(item) if item.checked => SharedString::from(format!("\u{2713} {title}")),
                _ => title,
            };
            div()
                .id(("block-menu-row", index))
                .debug_selector(move || format!("block-menu-row-{index}"))
                .px_3()
                .py_1()
                .when(on, |this| this.bg(active))
                .when(off, |this| this.text_color(muted))
                .pressable(!off)
                .when(!on && !off, |this| this.press_tint(cx))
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
            .track_scroll(&scroll.handle)
            .overflow_y_scroll()
            .flex()
            .flex_col();
        let snapshot = state.snapshot();
        let block = snapshot.get(menu.block);
        let (mut aligns, mut swatches) = (Vec::new(), Vec::new());
        // The list's child that holds the moved-to row, and how many
        // children the list has so far. The space above the first row is
        // a child of its own, not padding, so a row scrolled to the edge
        // is not drawn under it.
        let (mut chosen, mut children) = (None, 1);
        // Whether the moved-to row is a tune: an alignment, or not.
        let mut chosen_tune = None;
        list = list.child(div().h_1());
        for (index, (title, action)) in rows.into_iter().enumerate() {
            if index == 0 && turns > 0 {
                list = list.child(heading("Turn into"));
                children += 1;
            }
            let on = menu.selected == Some(index);
            let mark = Mark::of(on, crate::block_tunes::is_current(block, action));
            if let Some(chip) = crate::block_tunes::tune_chip(index, action, mark, cx) {
                let align = matches!(action, BlockAction::Align(_));
                chosen_tune = if on { Some(align) } else { chosen_tune };
                if align {
                    aligns.push(chip)
                } else {
                    swatches.push(chip)
                }
                continue;
            }
            if !aligns.is_empty() || !swatches.is_empty() {
                // The block's tunes, under the block's own heading.
                list = list.child(heading("Block"));
                children += 1;
                for (align, chips) in [(true, &mut aligns), (false, &mut swatches)] {
                    if !chips.is_empty() {
                        chosen = if chosen_tune == Some(align) { Some(children) } else { chosen };
                        list = list.child(crate::block_tunes::strip(std::mem::take(chips)));
                        children += 1;
                    }
                }
            }
            // The first row shows with what is above it.
            chosen = if on { Some(if index == 0 { 0 } else { children }) } else { chosen };
            list = list.child(row(index, title, action, cx));
            children += 1;
        }
        // A key moved to another row: scroll it into view, once, so the
        // wheel can still scroll away from it.
        if menu.selected != scroll.shown.get() {
            scroll.shown.set(menu.selected);
            if let Some(child) = chosen {
                scroll.handle.scroll_to_item(child);
            }
        }
        let list = list
            .child(div().h_1())
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.state.update(cx, |state, cx| state.close_block_menu(cx));
            }))
            .child(
                // Notes where the menu ended up, for tests and for hosts.
                // Its rows may run past what shows, which is held to
                // `most`. It is drawn inside what scrolls, so it moves
                // with the rows: take the scroll back off.
                canvas(
                    move |mut bounds, _, _| {
                        bounds.origin -= offset.offset();
                        bounds.size.height = bounds.size.height.min(most);
                        drawn.set(Some(bounds))
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .vertical_scrollbar(&scroll.handle);
        let floating = anchored().position(menu.at).snap_to_window().child(list);
        Some(deferred(floating).into_any_element())
    }
}
