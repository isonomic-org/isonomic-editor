// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text color: the names a color mark can carry, the theme colors they
//! draw in, and the row of swatches the format toolbar opens.

use std::ops::Range;

use editor_commands as cmd;
use editor_model::{Content, InlineText, Mark, MarkKind};
use ui::base::PressableExt as _;
use ui::component::{ActiveTheme as _, PressTintExt as _};
use ui::prelude::FluentBuilder as _;
use ui::{
    AnyElement, App, Bounds, Context, Hsla, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, Pixels, Styled as _, canvas, div,
};

use crate::state::EditorState;
use crate::view::EditorView;

/// The colors text can take from the toolbar, by the name the document
/// keeps, in the order the swatches show.
pub const TEXT_COLORS: [&str; 6] = ["red", "yellow", "green", "blue", "magenta", "cyan"];

/// The theme color a color name draws in. A name this view does not
/// know, from another editor or an import, draws as ordinary text.
pub(crate) fn text_color(name: &str, cx: &App) -> Option<Hsla> {
    let theme = cx.theme();
    Some(match name {
        "red" => theme.red,
        "yellow" => theme.yellow,
        "green" => theme.green,
        "blue" => theme.blue,
        "magenta" => theme.magenta,
        "cyan" => theme.cyan,
        _ => return None,
    })
}

/// The theme color a block's background tune draws in: the light
/// color of a name the view knows; none for any other.
pub(crate) fn background_color(name: &str, cx: &App) -> Option<Hsla> {
    let theme = cx.theme();
    Some(match name {
        "red" => theme.red_light,
        "yellow" => theme.yellow_light,
        "green" => theme.green_light,
        "blue" => theme.blue_light,
        "magenta" => theme.magenta_light,
        "cyan" => theme.cyan_light,
        _ => return None,
    })
}

/// The colors highlights draw in: the light theme color of a name the
/// view knows, and the default one for any other, `default` among them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Highlights {
    default: Hsla,
    named: [Hsla; TEXT_COLORS.len()],
}

impl Highlights {
    pub(crate) fn new(default: Hsla, cx: &App) -> Self {
        let theme = cx.theme();
        let named = [
            theme.red_light,
            theme.yellow_light,
            theme.green_light,
            theme.blue_light,
            theme.magenta_light,
            theme.cyan_light,
        ];
        Self { default, named }
    }

    /// The color a highlight of this name draws in.
    pub(crate) fn of(&self, name: &str) -> Hsla {
        TEXT_COLORS
            .iter()
            .position(|known| *known == name)
            .map_or(self.default, |at| self.named[at])
    }
}

/// The ranges of `text` drawn in a color of their own.
pub(crate) fn color_ranges(text: &InlineText, cx: &App) -> Vec<(Range<usize>, Hsla)> {
    text.spans()
        .filter_map(|(range, run)| Some((range, text_color(run.marks.color.as_deref()?, cx)?)))
        .collect()
}

/// The color ranges of a block's text, when it has any.
pub(crate) fn block_color_ranges(content: &Content, cx: &App) -> Vec<(Range<usize>, Hsla)> {
    match content {
        Content::Inline(text) => color_ranges(text, cx),
        _ => Vec::new(),
    }
}

impl EditorState {
    /// Colors the selected text, or takes its color away with `None`.
    /// With a caret, what is typed next takes the color.
    pub fn set_text_color(&mut self, color: Option<&str>, cx: &mut Context<Self>) {
        let doc = self.snapshot();
        if !self.selection.is_caret() {
            self.run(cmd::set_color(&doc, &self.selection, color), cx);
            return;
        }
        let Some(head) = self.head() else { return };
        let Some(Content::Inline(text)) = doc.get(head.block).map(|block| &block.content) else {
            return;
        };
        let mut marks = self.pending.take().unwrap_or_else(|| text.marks_at(head.offset));
        match color {
            Some(color) => marks.set(&Mark::Color(color.to_owned())),
            None => marks.clear(MarkKind::Color),
        }
        self.pending = Some(marks);
        cx.notify();
    }
}

impl EditorView {
    /// Whether the toolbar's row of colors is open.
    pub fn color_palette_open(&self) -> bool {
        self.frame.borrow().palette_open
    }

    /// Where the row of colors was drawn in the last frame.
    pub fn color_palette_bounds(&self) -> Option<Bounds<Pixels>> {
        self.frame.borrow().palette
    }

    /// The color whose swatch shows as on: the one all of the selected
    /// text shares. Text in two colors, or colored in part, has none.
    pub fn shared_color(&self, cx: &App) -> Option<String> {
        let state = self.state.read(cx);
        cmd::selection_value(&state.snapshot(), state.selection(), MarkKind::Color)
    }

    /// The swatch the keys are on, while the row of colors has them:
    /// `Some(None)` for None, `Some(Some(name))` for a color.
    pub fn palette_focus(&self) -> Option<Option<&'static str>> {
        let at = self.frame.borrow().palette_focus?;
        Some(at.checked_sub(1).and_then(|at| TEXT_COLORS.get(at).copied()))
    }

    /// Opens or closes the toolbar's row of colors.
    pub(crate) fn toggle_color_palette(&mut self, cx: &mut Context<Self>) {
        let mut frame = self.frame.borrow_mut();
        frame.palette_open = !frame.palette_open;
        frame.palette_focus = None;
        cx.notify();
    }

    /// Does what a swatch does: colors the selection, or with `None`
    /// takes its color away, and closes the row.
    pub fn press_color(&mut self, color: Option<&str>, cx: &mut Context<Self>) {
        self.frame.borrow_mut().palette_open = false;
        self.state.update(cx, |state, cx| state.set_text_color(color, cx));
        cx.notify();
    }

    /// The row of swatches under the toolbar's buttons: "None", then a
    /// letter in each color. Each shows the pointing hand and takes the
    /// hover and press wash; the selection's own color shows as on.
    pub(crate) fn render_palette(&self, cx: &mut Context<Self>) -> AnyElement {
        let current = self.shared_color(cx);
        let (radius, active) = (cx.theme().radius, cx.theme().list_active);
        let (ring, popover) = (cx.theme().ring, cx.theme().popover);
        let focus = self.frame.borrow().palette_focus;
        let none = std::iter::once((None, "None", None));
        let named = TEXT_COLORS.iter().map(|name| (Some(*name), "A", text_color(name, cx)));
        let swatches: Vec<_> = none.chain(named).collect();
        let swatches = swatches.into_iter().enumerate().map(|(index, (name, label, color))| {
            let on = name.is_some() && name == current.as_deref();
            div()
                .id(("color-swatch", index))
                .px_2()
                .py_1()
                .rounded(radius)
                .border_1()
                .border_color(if focus == Some(index) { ring } else { popover })
                .when(on, |this| this.bg(active))
                .pressable(true)
                .when(!on, |this| this.press_tint(cx))
                .when_some(color, |this, color| this.text_color(color))
                .child(label)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.press_color(name, cx);
                    }),
                )
        });
        let frame = self.frame.clone();
        div()
            .id("color-palette")
            .flex()
            .flex_row()
            .gap_1()
            .relative()
            .children(swatches)
            .child(
                // Notes where the row ended up, for tests and hosts.
                canvas(
                    move |bounds, _, _| frame.borrow_mut().palette = Some(bounds),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .into_any_element()
    }
}

#[cfg(test)]
impl Highlights {
    /// Highlights in plain black, for tests that build nodes with no app.
    pub(crate) fn plain() -> Self {
        let black = ui::Hsla::default();
        Self { default: black, named: [black; TEXT_COLORS.len()] }
    }
}
