// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Something the document only refers to: tallies the demo keeps itself,
//! by name, shown in embed blocks. Two embeds of one tally show the same
//! count, a change to it is no edit of the document, and the count is
//! written down in the block as the text that stands for it.

use std::collections::BTreeMap;

use isonomic_editor::extend::{EmbedCx, EmbedHandle, EmbedView};
use isonomic_editor::ui::component::Disableable as _;
use isonomic_editor::ui::component::button::Button;
use isonomic_editor::ui::component::h_flex;
use isonomic_editor::ui::{
    AnyElement, App, BorrowAppContext as _, FocusHandle, Global, InteractiveElement as _,
    IntoElement as _, KeyDownEvent, ParentElement as _, Styled as _, Window, div,
};

/// The engine's name in the documents.
pub const TALLY: &str = "tally";

/// The demo's tallies, by name. They last as long as the demo runs; an
/// app would keep them where it keeps its data.
#[derive(Default)]
struct Tallies(BTreeMap<String, i64>);

impl Global for Tallies {}

/// The count of the tally called `name`.
pub fn count(name: &str, cx: &App) -> i64 {
    cx.try_global::<Tallies>().and_then(|all| all.0.get(name).copied()).unwrap_or(0)
}

/// Adds `by` to a tally, and tells the block what now stands for it.
fn add(name: &str, by: i64, handle: &EmbedHandle, cx: &mut App) {
    let now = cx.update_default_global(|all: &mut Tallies, _| {
        let count = all.0.entry(name.to_owned()).or_default();
        *count = count.saturating_add(by);
        *count
    });
    handle.describe(cx, name, &format!("Count: {now}"));
    cx.refresh_windows();
}

/// How a tally is drawn: its name, its count and a button to add one.
/// With the keyboard in it, Up and Down change the count.
pub struct TallyView;

#[derive(Default)]
struct Focus(Option<FocusHandle>);

impl EmbedView for TallyView {
    fn render(&self, embed: &EmbedCx<'_>, window: &mut Window, cx: &mut App) -> AnyElement {
        let name = embed.reference().to_owned();
        let (handle, read_only) = (embed.handle(), embed.is_read_only());
        let label = format!("{name}: {}", count(&name, cx));
        let focus = self.focus(embed, window, cx);
        let (keyed, key_handle) = (name.clone(), handle.clone());
        let row = h_flex()
            .p_3()
            .gap_2()
            .child(div().flex_1().child(label))
            .child(div().debug_selector(|| "tally-add".to_owned()).child(
                Button::new("add").label("Add one").disabled(read_only).on_click(
                    move |_, _, cx| {
                        add(&name, 1, &handle, cx);
                    },
                ),
            ))
            .on_key_down(move |event: &KeyDownEvent, _, cx| {
                let by = match event.keystroke.key.as_str() {
                    "up" => 1,
                    "down" => -1,
                    _ => return,
                };
                if !read_only {
                    add(&keyed, by, &key_handle, cx);
                }
            });
        match focus {
            Some(focus) => row.track_focus(&focus).into_any_element(),
            None => row.into_any_element(),
        }
    }

    fn focus(&self, embed: &EmbedCx<'_>, _: &mut Window, cx: &mut App) -> Option<FocusHandle> {
        let kept = embed.state::<Focus>(cx);
        Some(kept.update(cx, |kept, cx| kept.0.get_or_insert_with(|| cx.focus_handle()).clone()))
    }
}
