// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The handle beside each row: hidden until the row is hovered, it
//! picks the block up or opens its menu.

use editor_model::BlockId;
use ui::base::PressableExt as _;
use ui::component::{ActiveTheme as _, Icon, IconName, PressTintExt as _, Sizable as _};
use ui::{
    AnyElement, App, Entity, FocusHandle, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, Pixels, Styled as _, Window, canvas, div,
};

use crate::state::EditorState;
use crate::surface::SharedFrame;

/// The width of the space at the start of every row where its handle
/// shows.
pub(crate) const GUTTER_REMS: f32 = 1.5;
/// The group every row belongs to, so its handle shows on hover.
const ROW_GROUP: &str = "editor-row";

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
/// A row that starts at the right (`rtl`) has its indent and handle there.
pub(crate) fn row_with_handle(
    id: BlockId,
    row: AnyElement,
    handle: AnyElement,
    (indent, rtl): (Pixels, bool),
    marks: Vec<AnyElement>,
    frame: &SharedFrame,
    window: &Window,
) -> AnyElement {
    let gutter = window.rem_size() * GUTTER_REMS;
    let frame = frame.clone();
    let note = canvas(
        move |bounds, _, _| {
            let text = match rtl {
                true => bounds.right() - indent - gutter,
                false => bounds.origin.x + indent + gutter,
            };
            // A table is many rows: it takes the space of all of them.
            let mut frame = frame.borrow_mut();
            let bounds = match frame.rows.get(&id) {
                Some((drawn, _)) => drawn.union(&bounds),
                None => bounds,
            };
            frame.rows.insert(id, (bounds, text));
            if rtl {
                frame.from_right.insert(id);
            }
        },
        |_, _, _, _| {},
    );
    let beside = div().absolute().top_0().bottom_0();
    let (out, beside) = match rtl {
        true => (div().pr(indent + gutter), beside.right(indent)),
        false => (div().pl(indent + gutter), beside.left(indent)),
    };
    out.group(ROW_GROUP)
        .relative()
        .child(note.absolute().top_0().left_0().size_full())
        // Frames and callout backgrounds of the blocks around it,
        // behind its content.
        .children(marks)
        .child(beside.child(handle))
        .child(row)
        .into_any_element()
}
