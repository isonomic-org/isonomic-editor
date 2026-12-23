// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The card of an embed nothing draws (B50): its title, the start of its
//! fallback text, and a control to open it in the app; or, while nothing
//! is chosen for it, a control to choose.

use editor_model::{Block, Document, Embed, Selection};
use ui::component::ActiveTheme as _;
use ui::prelude::FluentBuilder as _;
use ui::{
    AnyElement, App, Entity, FocusHandle, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, Styled as _, div,
};

use crate::custom::CustomRows;
use crate::media_rows::control;
use crate::state::EditorState;

/// What the controls of an embed's card say.
pub const OPEN_EMBED: &str = "Open";
pub const CHOOSE_EMBED: &str = "Choose what to show";
/// The most lines of fallback text the card shows.
pub const MOST_CARD_LINES: usize = 8;

/// The row of embed `block` as a card. A press selects the block.
pub(crate) fn embed_card(
    doc: &Document,
    block: &Block,
    key: u64,
    rows: &CustomRows,
    state: &Entity<EditorState>,
    focus: &FocusHandle,
    cx: &App,
) -> AnyElement {
    let Some(embed) = doc.block_ref(block.id).and_then(Embed::of) else {
        return div().into_any_element();
    };
    let theme = cx.theme();
    let (selected, read_only) = {
        let state = state.read(cx);
        (crate::unknown::is_selected(doc, state.selection(), block.id), state.is_read_only())
    };
    let name = match embed.name() {
        "" => "Embed",
        name => name,
    };
    let lines: Vec<&str> = embed.fallback.lines().collect();
    let more = lines.len() > MOST_CARD_LINES;
    let text = lines.iter().take(MOST_CARD_LINES).map(|line| {
        // A line with nothing in it still takes its height.
        let line = if line.is_empty() { " " } else { line };
        div().overflow_hidden().whitespace_nowrap().child(line.to_owned())
    });
    let id = block.id;
    let action = match (&rows.host, &rows.view) {
        (Some(_), Some(view)) if crate::embeds::is_unchosen(block) && !read_only => {
            let view = view.clone();
            Some(
                control(("embed-choose", key as usize), CHOOSE_EMBED, cx, move |cx| {
                    let _ = view.update(cx, |view, cx| view.pick_embed(id, cx));
                })
                .into_any_element(),
            )
        }
        (Some(host), _) if !crate::embeds::is_unchosen(block) => {
            let (host, embed) = (host.clone(), embed.clone());
            Some(
                control(("embed-open", key as usize), OPEN_EMBED, cx, move |cx| {
                    host.open_embed(&embed, cx);
                })
                .into_any_element(),
            )
        }
        _ => None,
    };
    let (state, focus) = (state.clone(), focus.clone());
    div()
        .id(("embed-card", key as usize))
        .w_full()
        .min_w_0()
        .px_3()
        .py_2()
        .rounded(theme.radius)
        .border_1()
        .border_color(if selected { theme.ring } else { theme.border })
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_color(theme.foreground)
                        .child(name.to_owned()),
                )
                .children(action),
        )
        .when(!lines.is_empty(), |card| {
            let text = div().text_sm().text_color(theme.muted_foreground).children(text);
            card.child(text.when(more, |text| text.child("…")))
        })
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            window.focus(&focus, cx);
            state.update(cx, |state, cx| state.select(Selection::Blocks(vec![id]), cx));
        })
        .into_any_element()
}
