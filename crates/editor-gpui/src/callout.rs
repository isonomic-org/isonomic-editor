// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A callout: its row on a muted background with its icon before its
//! text, a list of icons the icon opens, and its children drawn inside
//! the same background.

use editor_blocks::CALLOUT_ICON;
use editor_commands as cmd;
use editor_model::{Block, BlockId, Document, PropValue, kinds};
use ui::base::PressableExt as _;
use ui::component::{ActiveTheme as _, PressTintExt as _};
use ui::{
    AnyElement, App, Bounds, Entity, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, Pixels, Styled as _, canvas, div,
};

use crate::state::EditorState;
use crate::surface::SharedFrame;

/// The icons the list offers, in the order it shows them. The first is
/// the icon a new callout has.
pub const CALLOUT_ICONS: &[&str] = &[
    CALLOUT_ICON,
    "\u{2139}\u{FE0F}",
    "\u{26A0}\u{FE0F}",
    "\u{2757}",
    "\u{2705}",
    "\u{274C}",
    "\u{1F4CC}",
    "\u{1F4DD}",
    "\u{1F4E3}",
    "\u{1F50D}",
    "\u{1F680}",
    "\u{1F525}",
    "\u{2B50}",
    "\u{2753}",
    "\u{1F512}",
    "\u{1F389}",
];

/// The icon a callout shows: its own, or the default when it has none.
pub fn callout_icon(block: &Block) -> &str {
    let icon = block.props.get("icon").and_then(PropValue::as_text).unwrap_or(CALLOUT_ICON);
    if icon.is_empty() { CALLOUT_ICON } else { icon }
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
        self.focus_current_choice();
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
        let tx = cmd::set_prop(&doc, id, "icon", PropValue::Text(icon.to_owned()));
        self.run(tx, cx)
    }
}

/// Whether `id` has children that are drawn: a callout's background then
/// goes on under them.
fn draws_children(doc: &Document, id: BlockId) -> bool {
    !doc.children(Some(id)).is_empty()
}

fn noted(
    frame: &SharedFrame,
    note: impl Fn(&mut crate::surface::Frame, Bounds<Pixels>) + 'static,
) -> AnyElement {
    let frame = frame.clone();
    canvas(move |bounds, _, _| note(&mut frame.borrow_mut(), bounds), |_, _, _, _| {})
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element()
}

/// A callout's row: the icon, which opens the list of icons, before its
/// text; the list under the row while it is open. With children, the
/// background goes on under them (see [`inside_callouts`]).
#[allow(clippy::too_many_arguments)]
pub(crate) fn callout(
    doc: &Document,
    block: &Block,
    key: u64,
    row: AnyElement,
    rtl: bool,
    state: &Entity<EditorState>,
    frame: &SharedFrame,
    cx: &App,
) -> AnyElement {
    let id = block.id;
    let (open, read_only) = {
        let state = state.read(cx);
        (state.icon_picker() == Some(id), state.is_read_only())
    };
    let radius = cx.theme().radius;
    let icon = callout_icon(block).to_owned();
    let icon = if read_only {
        div().flex_none().child(icon).into_any_element()
    } else {
        let state = state.clone();
        div()
            .id(("callout-icon", key as usize))
            .flex_none()
            .relative()
            .rounded(radius)
            .pressable(true)
            .press_tint(cx)
            .child(icon)
            .child(noted(frame, move |frame, bounds| {
                frame.icon_buttons.insert(id, bounds);
            }))
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                cx.stop_propagation();
                state.update(cx, |state, cx| state.toggle_icon_picker(id, cx));
            })
            .into_any_element()
    };
    let body = crate::direction::row_from(rtl)
        .items_start()
        .gap_2()
        .px_3()
        .py_2()
        .bg(cx.theme().muted)
        .child(icon)
        .child(div().flex_1().min_w_0().child(row));
    // With children under it, its corners at the bottom are square so
    // the background runs on into theirs.
    let body = match draws_children(doc, id) {
        true => body.rounded_t(radius),
        false => body.rounded(radius),
    };
    if !open {
        return body.into_any_element();
    }
    let current = callout_icon(block).to_owned();
    let focus = state.read(cx).picker_focus();
    let (ring, popover) = (cx.theme().ring, cx.theme().popover);
    let mut list = div()
        .id(("callout-icons", key as usize))
        .flex()
        .flex_row()
        .flex_wrap()
        .gap_1()
        .p_1()
        .rounded(radius)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().popover);
    for (index, choice) in CALLOUT_ICONS.iter().enumerate() {
        let state = state.clone();
        let mut item = div()
            .id(("callout-icon-choice", index))
            .relative()
            .px_1()
            .rounded(radius)
            // The choice the keys are on has a ring.
            .border_1()
            .border_color(if focus == Some(index) { ring } else { popover })
            .pressable(true)
            .press_tint(cx)
            .child(*choice)
            .child(noted(frame, move |frame, bounds| {
                frame.icon_choices.insert(index, bounds);
            }))
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                cx.stop_propagation();
                state.update(cx, |state, cx| state.set_callout_icon(id, choice, cx));
            });
        if *choice == current {
            item = item.bg(cx.theme().accent);
        }
        list = list.child(item);
    }
    div().flex().flex_col().gap_1().child(body).child(list).into_any_element()
}

/// The fills that draw a row inside the callouts around it: one per
/// callout ancestor, from that callout's left edge to the row's right
/// edge, behind the row's content. The last row drawn inside a callout
/// has its bottom corners rounded, unless it is a table, whose block
/// is drawn as many rows. `collapsed` says which toggles hide their
/// children.
pub(crate) fn inside_callouts(
    doc: &Document,
    id: BlockId,
    collapsed: &dyn Fn(BlockId) -> bool,
    gutter: Pixels,
    step: Pixels,
    cx: &App,
) -> Vec<AnyElement> {
    let radius = cx.theme().radius;
    let mut fills = Vec::new();
    let mut at = doc.parent(id);
    while let Some(ancestor) = at {
        if doc.get(ancestor).is_some_and(|block| block.kind.is(kinds::CALLOUT)) {
            let depth = doc.depth(ancestor).saturating_sub(1);
            let left = gutter + step * depth as f32;
            let fill = div().absolute().top_0().bottom_0().bg(cx.theme().muted);
            let fill = match crate::direction::starts_right(doc, ancestor, cx) {
                true => fill.left_0().right(left),
                false => fill.left(left).right_0(),
            };
            let table = doc.get(id).is_some_and(|block| block.kind.is(kinds::TABLE));
            let fill = match !table && last_inside(doc, ancestor, id, collapsed) {
                true => fill.rounded_b(radius),
                false => fill,
            };
            fills.push(fill.into_any_element());
        }
        at = doc.parent(ancestor);
    }
    fills.reverse();
    fills
}

/// Whether `id` is the last block drawn, in reading order, inside
/// `callout`: a collapsed toggle's children are not drawn.
fn last_inside(
    doc: &Document,
    callout: BlockId,
    id: BlockId,
    collapsed: &dyn Fn(BlockId) -> bool,
) -> bool {
    let mut last = callout;
    while let Some(child) = doc.children(Some(last)).last() {
        last = *child;
        if collapsed(last) {
            break;
        }
    }
    last == id
}

impl crate::view::EditorView {
    /// Where a callout's icon was drawn in the last frame.
    pub fn icon_button_bounds(&self, id: BlockId) -> Option<Bounds<Pixels>> {
        self.frame.borrow().icon_buttons.get(&id).copied()
    }

    /// Where an entry of the open list of icons was drawn, by its place
    /// in [`CALLOUT_ICONS`].
    pub fn icon_choice_bounds(&self, index: usize) -> Option<Bounds<Pixels>> {
        self.frame.borrow().icon_choices.get(&index).copied()
    }
}
