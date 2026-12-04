// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How the tier 2 blocks with chrome of their own are drawn: a
//! callout's frame and icon, and a table of contents.

use editor_blocks::CALLOUT_ICON;
use editor_commands as cmd;
use editor_model::{Block, BlockId, Document, PropValue, Selection};
use ui::base::PressableExt as _;
use ui::component::{ActiveTheme as _, PressTintExt as _};
use ui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, Styled as _, canvas, div, rems,
};

use crate::state::EditorState;
use crate::surface::SharedFrame;

/// How far each level of the table of contents is indented, in rems.
const CONTENTS_INDENT_REMS: f32 = 1.;
/// What an empty table of contents says.
pub const NO_HEADINGS: &str = "Add a heading to list it here";

/// A callout: its row on a muted background, its icon before its text.
pub(crate) fn callout(block: &Block, row: AnyElement, cx: &App) -> AnyElement {
    let icon = block.props.get("icon").and_then(PropValue::as_text).unwrap_or(CALLOUT_ICON);
    let icon = if icon.is_empty() { CALLOUT_ICON } else { icon };
    div()
        .flex()
        .flex_row()
        .items_start()
        .gap_2()
        .px_3()
        .py_2()
        .rounded(cx.theme().radius)
        .bg(cx.theme().muted)
        .child(div().flex_none().child(icon.to_owned()))
        .child(div().flex_1().min_w_0().child(row))
        .into_any_element()
}

/// A table of contents: one row per heading, indented by its level.
/// Pressing one puts the caret at the start of that heading, which
/// brings it into view. Each shows the pointing hand and takes the
/// hover and press wash.
pub(crate) fn table_of_contents(
    doc: &Document,
    key: u64,
    state: &Entity<EditorState>,
    frame: &SharedFrame,
    cx: &App,
) -> AnyElement {
    let entries = cmd::outline(doc);
    let muted = cx.theme().muted_foreground;
    let mut list = div().id(("table-of-contents", key as usize)).flex().flex_col().py_1();
    if entries.is_empty() {
        return list.child(div().px_2().text_color(muted).child(NO_HEADINGS)).into_any_element();
    }
    for (index, entry) in entries.into_iter().enumerate() {
        let (state, frame, heading) = (state.clone(), frame.clone(), entry.block);
        let indent = rems(CONTENTS_INDENT_REMS * f32::from(entry.level - 1));
        list = list.child(
            div()
                .id(("contents-entry", index))
                .relative()
                .ml(indent)
                .px_2()
                .rounded(cx.theme().radius)
                .text_color(muted)
                .underline()
                .pressable(true)
                .press_tint(cx)
                .child(entry.text)
                .child(
                    canvas(
                        move |bounds, _, _| {
                            frame.borrow_mut().contents.insert(heading, bounds);
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                )
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    cx.stop_propagation();
                    state.update(cx, |state, cx| state.go_to_block(heading, cx));
                }),
        );
    }
    list.into_any_element()
}

impl EditorState {
    /// Puts the caret at the start of a block, opening any toggle it
    /// is in, so the view brings it into view.
    pub fn go_to_block(&mut self, id: BlockId, cx: &mut ui::Context<Self>) {
        if self.snapshot().get(id).is_some_and(|block| block.content.has_text()) {
            self.select(Selection::caret(id, 0), cx);
        }
    }
}

impl crate::view::EditorView {
    /// Where a heading's entry in a table of contents was drawn in the
    /// last frame.
    pub fn contents_entry_bounds(&self, heading: BlockId) -> Option<ui::Bounds<ui::Pixels>> {
        self.frame.borrow().contents.get(&heading).copied()
    }
}
