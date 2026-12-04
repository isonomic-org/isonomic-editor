// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A callout: its frame and icon, around its text and what it holds,
//! and the list of icons a press on the icon opens.

use editor_blocks::CALLOUT_ICON;
use editor_commands as cmd;
use editor_model::{Block, BlockId, PropValue, kinds};
use ui::component::ActiveTheme as _;
use ui::{
    AnyElement, App, Bounds, Entity, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, Pixels, Styled as _, div,
};

use crate::code::{Chosen as _, noted, pressable};
use crate::state::EditorState;
use crate::surface::SharedFrame;

/// The icons the list offers; the first is a new callout's.
pub const CALLOUT_ICONS: &[&str] = &[
    CALLOUT_ICON,
    "\u{2139}\u{FE0F}",
    "\u{26A0}\u{FE0F}",
    "\u{2705}",
    "\u{274C}",
    "\u{1F4CC}",
    "\u{1F4DD}",
    "\u{1F525}",
    "\u{2B50}",
    "\u{2753}",
];

/// A callout's icon, or the default where it has none.
pub fn callout_icon(block: &Block) -> &str {
    match block.props.get("icon").and_then(PropValue::as_text) {
        Some(icon) if !icon.is_empty() => icon,
        _ => CALLOUT_ICON,
    }
}

impl EditorState {
    /// The callout whose list of icons is open.
    pub fn icon_picker(&self) -> Option<BlockId> {
        self.icon_picker
    }

    /// Opens a callout's list of icons, or closes it if it is open.
    /// Nothing opens in a read-only editor.
    pub fn toggle_icon_picker(&mut self, id: BlockId, cx: &mut ui::Context<Self>) {
        let callout = self.snapshot().get(id).is_some_and(|block| block.kind.is(kinds::CALLOUT));
        self.icon_picker = match self.icon_picker {
            Some(open) if open == id => None,
            _ if callout && !self.is_read_only() => Some(id),
            _ => None,
        };
        cx.notify();
    }

    pub fn close_icon_picker(&mut self, cx: &mut ui::Context<Self>) {
        if self.icon_picker.take().is_some() {
            cx.notify();
        }
    }

    /// Sets a callout's icon, as one undo step, and closes the list.
    /// `false` when nothing changed.
    pub fn set_callout_icon(
        &mut self,
        id: BlockId,
        icon: &str,
        cx: &mut ui::Context<Self>,
    ) -> bool {
        self.close_icon_picker(cx);
        let doc = self.snapshot();
        self.run(cmd::set_prop(&doc, id, "icon", PropValue::Text(icon.to_owned())), cx)
    }
}

/// A callout: its row on a muted background, its icon before its text.
/// The icon is a button that opens the list of icons over the text,
/// showing the pointing hand and taking the hover and press wash. A
/// read-only editor shows the icon and nothing to press.
pub(crate) fn callout(
    block: &Block,
    key: u64,
    row: AnyElement,
    state: &Entity<EditorState>,
    frame: &SharedFrame,
    cx: &App,
) -> AnyElement {
    let id = block.id;
    let icon = callout_icon(block).to_owned();
    let (open, read_only) = {
        let state = state.read(cx);
        (state.icon_picker() == Some(id), state.is_read_only())
    };
    let button = if read_only {
        div().flex_none().child(icon.clone()).into_any_element()
    } else {
        let state = state.clone();
        pressable(div().id(("callout-icon", key as usize)), cx)
            .flex_none()
            .text_color(cx.theme().foreground)
            .child(icon.clone())
            .child(noted(frame, move |frame, bounds| {
                frame.icon_buttons.insert(id, bounds);
            }))
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                cx.stop_propagation();
                state.update(cx, |state, cx| state.toggle_icon_picker(id, cx));
            })
            .into_any_element()
    };
    let mut text = div().flex().flex_col().gap_1().flex_1().min_w_0();
    if open {
        let mut list = div()
            .id(("callout-icons", key as usize))
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_1()
            .p_1()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().popover);
        for (index, choice) in CALLOUT_ICONS.iter().enumerate() {
            let state = state.clone();
            list = list.child(
                pressable(div().id(("callout-icon-choice", index)), cx)
                    .when_chosen(*choice == icon, cx)
                    .text_color(cx.theme().foreground)
                    .child(*choice)
                    .child(noted(frame, move |frame, bounds| {
                        frame.icon_choices.insert(index, bounds);
                    }))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        cx.stop_propagation();
                        state.update(cx, |state, cx| state.set_callout_icon(id, choice, cx));
                    }),
            );
        }
        text = text.child(list);
    }
    div()
        .flex()
        .flex_row()
        .items_start()
        .gap_2()
        .px_3()
        .py_2()
        .rounded(cx.theme().radius)
        .bg(cx.theme().muted)
        .child(button)
        .child(text.child(row))
        .into_any_element()
}

impl crate::view::EditorView {
    /// Where a callout's icon button was drawn in the last frame.
    pub fn icon_button_bounds(&self, id: BlockId) -> Option<Bounds<Pixels>> {
        self.frame.borrow().icon_buttons.get(&id).copied()
    }

    /// Where an icon of the open list of icons was drawn, by its place
    /// in [`CALLOUT_ICONS`].
    pub fn icon_choice_bounds(&self, index: usize) -> Option<Bounds<Pixels>> {
        self.frame.borrow().icon_choices.get(&index).copied()
    }
}
