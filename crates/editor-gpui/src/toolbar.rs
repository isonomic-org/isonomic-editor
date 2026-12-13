// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The format toolbar: while text is selected, a row of buttons floats
//! above the selection that bolds, italicizes, underlines, strikes,
//! marks as code, highlights or links it.

use editor_commands as cmd;
use editor_model::{MarkKind, Selection};
use ui::base::PressableExt as _;
use ui::base::text::editor_host::Caret;
use ui::component::{ActiveTheme as _, PressTintExt as _, ThemeStyled as _};
use ui::prelude::FluentBuilder as _;
use ui::{
    Anchor, AnyElement, Bounds, Context, Div, FontWeight, InteractiveElement as _,
    IntoElement as _, MouseButton, ParentElement as _, Pixels, Stateful, Styled as _, Window,
    anchored, canvas, deferred, div, point, px,
};

use crate::actions::{
    ToggleBold, ToggleCode, ToggleEquation, ToggleHighlight, ToggleItalic, ToggleStrike,
    ToggleUnderline,
};
use crate::view::EditorView;

/// The gap between the selection and the toolbar, in rems.
const GAP_REMS: f32 = 0.25;

/// A button of the toolbar: what it shows and what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatButton {
    Mark(MarkKind),
    /// Opens or closes the row of text colors.
    Color,
    Link,
}

/// The toolbar's buttons, in order, with their labels.
pub const FORMAT_BUTTONS: [(FormatButton, &str); 8] = [
    (FormatButton::Mark(MarkKind::Bold), "B"),
    (FormatButton::Mark(MarkKind::Italic), "I"),
    (FormatButton::Mark(MarkKind::Underline), "U"),
    (FormatButton::Mark(MarkKind::Strike), "S"),
    (FormatButton::Mark(MarkKind::Code), "Code"),
    (FormatButton::Mark(MarkKind::Highlight), "Highlight"),
    (FormatButton::Color, "Color"),
    (FormatButton::Link, "Link"),
];

impl EditorView {
    /// Answers the mark keys on the editor's element.
    pub(crate) fn format_actions(
        &self,
        element: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        element
            .on_action(cx.listener(|this, _: &ToggleBold, _, cx| {
                this.edit(cx, |s, cx| s.toggle_mark(MarkKind::Bold, cx))
            }))
            .on_action(cx.listener(|this, _: &ToggleItalic, _, cx| {
                this.edit(cx, |s, cx| s.toggle_mark(MarkKind::Italic, cx))
            }))
            .on_action(cx.listener(|this, _: &ToggleUnderline, _, cx| {
                this.edit(cx, |s, cx| s.toggle_mark(MarkKind::Underline, cx))
            }))
            .on_action(cx.listener(|this, _: &ToggleStrike, _, cx| {
                this.edit(cx, |s, cx| s.toggle_mark(MarkKind::Strike, cx))
            }))
            .on_action(cx.listener(|this, _: &ToggleCode, _, cx| {
                this.edit(cx, |s, cx| s.toggle_mark(MarkKind::Code, cx))
            }))
            .on_action(cx.listener(|this, _: &ToggleHighlight, _, cx| {
                this.edit(cx, |s, cx| s.toggle_mark(MarkKind::Highlight, cx))
            }))
            .on_action(cx.listener(|this, _: &ToggleEquation, _, cx| {
                this.edit(cx, |s, cx| s.toggle_equation(cx))
            }))
    }

    fn close_toolbar_keys(&self) {
        let mut frame = self.frame.borrow_mut();
        frame.palette_open = false;
        (frame.toolbar_focus, frame.palette_focus) = (None, None);
    }

    /// Where the format toolbar was drawn in the last frame.
    pub fn format_toolbar_bounds(&self) -> Option<Bounds<Pixels>> {
        self.frame.borrow().toolbar
    }

    /// Does what a button of the toolbar does to the selection.
    pub fn press_format_button(
        &mut self,
        button: FormatButton,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match button {
            FormatButton::Mark(kind) => {
                self.state.update(cx, |state, cx| state.toggle_mark(kind, cx));
            }
            FormatButton::Color => self.toggle_color_palette(cx),
            FormatButton::Link => self.open_link_bar(window, cx),
        }
    }

    /// The toolbar, above the selected text. Nothing when no text is
    /// selected, while the pointer drags a selection, while a menu or
    /// the link bar is open, while the selection is the search's
    /// current match (it shows once the search closes, and would
    /// otherwise cover the search bar), or when the selection's start
    /// is not drawn.
    pub(crate) fn render_format_toolbar(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        {
            let mut frame = self.frame.borrow_mut();
            (frame.toolbar, frame.palette) = (None, None);
        }
        let state = self.state.read(cx);
        let selection = state.selection().clone();
        let Selection::Text { anchor, head } = selection else {
            self.close_toolbar_keys();
            return None;
        };
        let busy = state.insert_menu().is_some()
            || state.block_menu().is_some()
            || state.is_read_only()
            || state.selection_is_found();
        if anchor == head || busy || self.dragging || self.linking.is_some() {
            // The row of colors, and the keys, go with the toolbar.
            self.close_toolbar_keys();
            return None;
        }
        let doc = state.snapshot();
        let ranges = cmd::selection_ranges(&doc, &selection);
        let ((first, from), (last, to)) = (ranges.first()?, ranges.last()?);
        let (over, under) = {
            let frame = self.frame.borrow();
            let keys = self.keys.borrow();
            let leaf = frame.leaves.get(&keys.get(*first)?)?;
            let over = leaf.position_for_caret(Caret::new(from.start.min(leaf.len())));
            let under = keys.get(*last).and_then(|key| frame.leaves.get(&key)).map(|leaf| {
                let at = leaf.position_for_caret(Caret::new(to.end.min(leaf.len())));
                at + point(px(0.), leaf.caret_height())
            });
            (over, under)
        };
        // Above the selection when it fits there, under it when not.
        let gap = point(px(0.), window.rem_size() * GAP_REMS);
        let tall = window.line_height() * 2.;
        let (corner, at) = match under {
            Some(under) if over.y < tall => (Anchor::TopLeft, point(over.x, under.y) + gap),
            _ => (Anchor::BottomLeft, over - gap),
        };
        let (active, ring, popover) = (cx.theme().list_active, cx.theme().ring, cx.theme().popover);
        let focus = self.frame.borrow().toolbar_focus;
        let buttons = FORMAT_BUTTONS.iter().enumerate().map(|(index, (button, label))| {
            let button = *button;
            let on = match button {
                FormatButton::Mark(kind) => cmd::selection_has(&doc, &selection, kind),
                FormatButton::Color => self.frame.borrow().palette_open,
                FormatButton::Link => cmd::selection_has(&doc, &selection, MarkKind::Link),
            };
            div()
                .id(("format-button", index))
                .px_2()
                .py_1()
                .rounded(cx.theme().radius)
                // The button the keys are on has a ring.
                .border_1()
                .border_color(if focus == Some(index) { ring } else { popover })
                .when(on, |this| this.bg(active))
                .pressable(true)
                .when(!on, |this| this.press_tint(cx))
                .map(|this| match button {
                    FormatButton::Mark(MarkKind::Bold) => this.font_weight(FontWeight::BOLD),
                    FormatButton::Mark(MarkKind::Italic) => this.italic(),
                    FormatButton::Mark(MarkKind::Underline) => this.underline(),
                    FormatButton::Mark(MarkKind::Strike) => this.line_through(),
                    _ => this,
                })
                .child(*label)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.press_format_button(button, window, cx);
                    }),
                )
        });
        let buttons = div().flex().flex_row().gap_1().children(buttons);
        let palette = self.frame.borrow().palette_open.then(|| self.render_palette(cx));
        let frame = self.frame.clone();
        let bar = div()
            .id("format-toolbar")
            .occlude()
            .popover_style(cx)
            .p_1()
            .flex()
            .flex_col()
            .gap_1()
            .child(buttons)
            .children(palette)
            .child(
                // Notes where the toolbar ended up, for tests and hosts.
                canvas(
                    move |bounds, _, _| frame.borrow_mut().toolbar = Some(bounds),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            );
        let floating = anchored().anchor(corner).position(at).snap_to_window().child(bar);
        Some(deferred(floating).into_any_element())
    }
}
