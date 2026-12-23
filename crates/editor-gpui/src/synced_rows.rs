// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The row of a synced block (B53): its shared document inside a frame,
//! or, while that is not open, the copy the page keeps and what is the
//! matter.

use editor_model::{Block, Document, Selection, Synced};
use ui::component::ActiveTheme as _;
use ui::{
    AnyElement, App, Entity, FocusHandle, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, Styled as _, div,
};

use crate::custom::CustomRows;
use crate::embed_rows::MOST_CARD_LINES;
use crate::media_rows::control;
use crate::state::EditorState;
use crate::synced::SharedStatus;
use crate::synced_view::kept_lines;

/// What the row says while the shared document is asked for, when the
/// host has none, and when there is no host to ask.
pub const OPENING_SYNCED: &str = "Loading synced block";
pub const MISSING_SYNCED: &str = "This synced block could not be opened";
pub const CLOSED_SYNCED: &str = "Synced block";
/// What the control to ask for a missing one again says.
pub const RETRY_SYNCED: &str = "Try again";

/// The row of synced block `block`. A press on its frame selects the
/// block; one inside is its shared document's.
pub(crate) fn synced_row(
    doc: &Document,
    block: &Block,
    key: u64,
    rows: &CustomRows,
    state: &Entity<EditorState>,
    focus: &FocusHandle,
    cx: &mut App,
) -> AnyElement {
    let id = block.id;
    let shared = doc.block_ref(id).and_then(Synced::of).map(|at| at.shared).unwrap_or_default();
    let view = rows.view.as_ref().and_then(|view| view.upgrade());
    let placed = view.as_ref().and_then(|view| view.read(cx).placed_view(id, &shared)).cloned();
    let status = state.read(cx).shared_status(&shared);
    let asks =
        status == SharedStatus::Open || (status == SharedStatus::Closed && rows.host.is_some());
    if placed.is_none()
        && asks
        && let Some(view) = &rows.view
    {
        // After this frame, which is drawing the page's view.
        let view = view.clone();
        cx.defer(move |cx| {
            let _ = view.update(cx, |view, cx| view.show_synced(id, cx));
        });
    }
    let content = match placed {
        Some(placed) => {
            let entered = state.clone();
            div()
                .w_full()
                .min_w_0()
                // Before what is inside hears it: a press anywhere in here
                // puts the caret in the shared document.
                .capture_any_mouse_down(move |_, _, cx| {
                    entered.update(cx, |state, cx| state.enter_shared(id, cx));
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(placed)
                .into_any_element()
        }
        None => kept(doc, block, key, status, &shared, state, cx),
    };
    let theme = cx.theme();
    let selected = crate::unknown::is_selected(doc, state.read(cx).selection(), id);
    let (state, focus) = (state.clone(), focus.clone());
    div()
        .id(("synced-block", key as usize))
        .debug_selector(move || format!("synced-block-{id}"))
        .w_full()
        .min_w_0()
        .p_1()
        .rounded(theme.radius)
        .border_1()
        .border_color(if selected { theme.ring } else { theme.border })
        .child(content)
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            window.focus(&focus, cx);
            state.update(cx, |state, cx| {
                state.leave_shared(cx);
                state.select(Selection::Blocks(vec![id]), cx);
            });
        })
        .into_any_element()
}

/// The copy the page keeps, under what is the matter with the document
/// itself.
fn kept(
    doc: &Document,
    block: &Block,
    key: u64,
    status: SharedStatus,
    shared: &str,
    state: &Entity<EditorState>,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let says = match status {
        SharedStatus::Opening | SharedStatus::Open => OPENING_SYNCED,
        SharedStatus::Missing => MISSING_SYNCED,
        SharedStatus::Closed => CLOSED_SYNCED,
    };
    let retry = (status == SharedStatus::Missing).then(|| {
        let (state, shared) = (state.clone(), shared.to_owned());
        control(("synced-retry", key as usize), RETRY_SYNCED, cx, move |cx| {
            state.update(cx, |state, cx| state.forget_missing(&shared, cx));
        })
    });
    let lines = kept_lines(doc, block.id);
    let more = (lines.len() > MOST_CARD_LINES).then_some("…");
    let shown = lines.into_iter().take(MOST_CARD_LINES).map(|line| {
        // A line with nothing in it still takes its height.
        let line = if line.is_empty() { " ".to_owned() } else { line };
        div().overflow_hidden().whitespace_nowrap().child(line)
    });
    div()
        .px_2()
        .flex()
        .flex_col()
        .text_color(theme.muted_foreground)
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_sm()
                .child(div().flex_1().min_w_0().child(says))
                .children(retry),
        )
        .children(shown)
        .children(more)
        .into_any_element()
}
