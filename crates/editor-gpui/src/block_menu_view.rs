// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The block menu as it is drawn: its rows, headings and strips of
//! tunes, held to the space below where it opens, and a press on a row.

use ui::base::{PressableExt as _, TestSupportExt as _};
use ui::component::scroll::ScrollableElement as _;
use ui::component::{ActiveTheme as _, PressTintExt as _, ThemeStyled as _};
use ui::prelude::FluentBuilder as _;
use ui::{
    AnyElement, Bounds, ClipboardItem, Context, InteractiveElement as _, IntoElement as _,
    MouseButton, ParentElement as _, Pixels, Point, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, anchored, canvas, deferred, div, rems,
};

use crate::block_menu::{BlockAction, block_link};
use crate::block_tunes::Mark;
use crate::view::EditorView;

/// The narrowest the menu is drawn, in rems.
const MENU_REMS: f32 = 14.;
/// How much of the window's height the menu leaves free, in rems.
const MENU_MARGIN_REMS: f32 = 1.;
/// The least height the menu is held to, in rems, however near the
/// window's bottom it opens.
const MENU_LEAST_REMS: f32 = 12.;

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
        let block = self.state.read(cx).block_menu().map(|menu| menu.block);
        self.state.update(cx, |state, cx| state.choose_block_action(action, cx));
        if let Some(block) = block.filter(|_| action == BlockAction::CopySynced) {
            self.copy_synced(block, cx);
        }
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
        let snapshot = state.snapshot();
        let row = |index: usize, title: SharedString, action, cx: &mut Context<Self>| {
            let on = menu.selected == Some(index);
            let item = match action {
                BlockAction::Custom(at) => items.get(at),
                _ => None,
            };
            let off = item.is_some_and(|item| !item.enabled);
            // A checked row of a view, or an app's tune the block has.
            let block = snapshot.get(menu.block);
            let checked = item.is_some_and(|item| item.checked)
                || crate::block_tunes::app_tune_on(snapshot.registry(), block, action)
                || crate::table_menu::switch_on(block, action);
            let name = title.clone();
            let title =
                if checked { SharedString::from(format!("\u{2713} {title}")) } else { title };
            let role = if checked { Role::MenuItemCheckBox } else { Role::MenuItem };
            div()
                .id(("block-menu-row", index))
                .role(role)
                .aria_label(name)
                .aria_selected(on)
                .when(on, |row| row.aria_active_descendant())
                .when(checked, |row| row.aria_toggled(ui::accesskit::Toggled::True))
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
            .role(Role::Menu)
            .aria_label("Block menu")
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
        let mut headed = false;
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
            let first_tune = matches!(action, BlockAction::Tune(..)) && !headed;
            if !aligns.is_empty() || !swatches.is_empty() || first_tune {
                // The block's tunes, under the block's own heading.
                list = list.child(heading("Block"));
                children += 1;
                headed = true;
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
            list = list.child(row(index, title, action, cx).test_support());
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
