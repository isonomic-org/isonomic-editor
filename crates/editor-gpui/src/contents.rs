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
    ParentElement as _, Styled, canvas, div,
};

use crate::state::EditorState;
use crate::surface::SharedFrame;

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

/// An equation block: its source, then the equation set as text,
/// centered, or a hint while the source is empty.
pub(crate) fn equation(block: &Block, source: AnyElement, cx: &App) -> AnyElement {
    let set = editor_formats::typeset_tex(block.content.text());
    let (shown, color) = match set.is_empty() {
        true => ("Empty equation".to_owned(), cx.theme().muted_foreground),
        false => (set, cx.theme().foreground),
    };
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(source)
        .child(div().w_full().py_2().text_center().text_color(color).child(shown))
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
        list = list.child(
            indent(div().id(("contents-entry", index)), entry.level)
                .relative()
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

/// Indents a table of contents entry by its heading's level, from the
/// spacing scale: none for level 1, one step for each level below it.
fn indent<E: Styled>(entry: E, level: u8) -> E {
    match level {
        0 | 1 => entry,
        2 => entry.ml_4(),
        _ => entry.ml_8(),
    }
}

impl EditorState {
    /// Puts the caret at the start of a block and opens every toggle
    /// it is in, so the view draws it and brings it into view.
    pub fn go_to_block(&mut self, id: BlockId, cx: &mut ui::Context<Self>) {
        if !self.snapshot().edits_text(id) {
            return;
        }
        let doc = self.snapshot();
        let mut at = doc.parent(id);
        while let Some(parent) = at {
            self.set_collapsed(parent, false, cx);
            at = doc.parent(parent);
        }
        self.select(Selection::caret(id, 0), cx);
    }
}

impl crate::view::EditorView {
    /// Where a heading's entry in a table of contents was drawn in the
    /// last frame.
    pub fn contents_entry_bounds(&self, heading: BlockId) -> Option<ui::Bounds<ui::Pixels>> {
        self.frame.borrow().contents.get(&heading).copied()
    }
}
