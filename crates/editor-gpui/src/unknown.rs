// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The unknown block: how a block of a type the document's registry
//! does not know is drawn. Its data is kept whole, but the editor does
//! not know what its text means, so it is one row that names the type
//! and shows the first line of the text, and a press selects it as a
//! block. Its children are rows of their own, drawn as usual.

use editor_commands as cmd;
use editor_model::{ATOM_CHAR, Block, BlockId, Document, Selection};
use ui::component::ActiveTheme as _;
use ui::{
    AnyElement, App, Entity, FocusHandle, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, Styled as _, div,
};

use crate::state::EditorState;

/// The first line of an unknown block's text as its row shows it:
/// without inline atoms, trimmed, and `None` when nothing is left.
pub fn unknown_first_line(block: &Block) -> Option<String> {
    let line = block.content.text().lines().next().unwrap_or("");
    let line: String = line.chars().filter(|ch| *ch != ATOM_CHAR).collect();
    let line = line.trim();
    (!line.is_empty()).then(|| line.to_owned())
}

/// Whether the selection takes in block `id` whole: it, or a block it
/// is nested in, is selected, or a text selection crosses it.
pub(crate) fn is_selected(doc: &Document, selection: &Selection, id: BlockId) -> bool {
    match selection {
        Selection::Blocks(blocks) => blocks.iter().any(|at| *at == id || doc.is_ancestor(*at, id)),
        Selection::Text { .. } => {
            cmd::selection_ranges(doc, selection).iter().any(|(at, _)| *at == id)
        }
        Selection::Cells { .. } => false,
    }
}

/// The row of an unknown block: its type's name in muted text, then
/// the first line of its text when it has any, on the selection's
/// color while the selection takes it in. Pressing it gives the editor
/// the keyboard and selects the block.
pub(crate) fn unknown_block(
    doc: &Document,
    block: &Block,
    key: u64,
    state: &Entity<EditorState>,
    focus: &FocusHandle,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let id = block.id;
    let selected = is_selected(doc, state.read(cx).selection(), id);
    let (state, focus) = (state.clone(), focus.clone());
    let mut row = div()
        .id(("unknown-block", key as usize))
        .flex()
        .flex_row()
        .gap_2()
        .px_2()
        .py_1()
        .min_w_0()
        .rounded(theme.radius)
        .text_color(theme.muted_foreground)
        .bg(if selected { theme.selection } else { theme.muted })
        .child(div().flex_none().child(block.kind.as_str().to_owned()));
    if let Some(line) = unknown_first_line(block) {
        row = row.child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().child(line));
    }
    row.on_mouse_down(MouseButton::Left, move |_, window, cx| {
        cx.stop_propagation();
        window.focus(&focus, cx);
        state.update(cx, |state, cx| state.select(Selection::Blocks(vec![id]), cx));
    })
    .into_any_element()
}
