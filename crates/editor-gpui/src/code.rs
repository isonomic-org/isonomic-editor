// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A code block's language: a button above the code that says it, and
//! the list of languages the button opens.

use editor_commands as cmd;
use editor_model::{Block, BlockId, PropValue, kinds};
use ui::base::PressableExt as _;
use ui::component::{ActiveTheme as _, PressTintExt as _};
use ui::{
    AnyElement, App, Bounds, Entity, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, Pixels, Stateful, Styled as _, canvas, div,
};

use crate::state::EditorState;
use crate::surface::{Frame, SharedFrame};

/// The languages the list offers: what it shows, and the name the
/// block keeps. The empty name is plain text, the block's default.
pub const CODE_LANGUAGES: &[(&str, &str)] = &[
    ("Plain text", ""),
    ("Bash", "bash"),
    ("C", "c"),
    ("C++", "cpp"),
    ("CSS", "css"),
    ("Go", "go"),
    ("HTML", "html"),
    ("Java", "java"),
    ("JavaScript", "javascript"),
    ("JSON", "json"),
    ("Markdown", "markdown"),
    ("Python", "python"),
    ("Rust", "rust"),
    ("SQL", "sql"),
    ("TypeScript", "typescript"),
    ("YAML", "yaml"),
];

/// A code block's language, as the block keeps it.
pub fn code_language(block: &Block) -> &str {
    block.props.get("language").and_then(PropValue::as_text).unwrap_or("")
}

/// What the button says for a language: its name in the list, or the
/// name as the block keeps it when the list does not have it.
pub fn language_label(language: &str) -> &str {
    CODE_LANGUAGES.iter().find(|(_, name)| *name == language).map_or(language, |(label, _)| label)
}

impl EditorState {
    /// The code block whose list of languages is open.
    pub fn language_picker(&self) -> Option<BlockId> {
        self.language_picker
    }

    /// Opens a code block's list of languages, or closes it if it is
    /// open. Nothing opens in a read-only editor.
    pub fn toggle_language_picker(&mut self, id: BlockId, cx: &mut ui::Context<Self>) {
        let code = self.snapshot().get(id).is_some_and(|block| block.kind.is(kinds::CODE));
        self.language_picker = match self.language_picker {
            Some(open) if open == id => None,
            _ if code && !self.is_read_only() => Some(id),
            _ => None,
        };
        self.focus_current_choice();
        cx.notify();
    }

    pub fn close_language_picker(&mut self, cx: &mut ui::Context<Self>) {
        if self.language_picker.take().is_some() {
            cx.notify();
        }
    }

    /// Sets a code block's language, as one undo step, and closes the
    /// list. `false` when nothing changed.
    pub fn set_code_language(
        &mut self,
        id: BlockId,
        language: &str,
        cx: &mut ui::Context<Self>,
    ) -> bool {
        self.close_language_picker(cx);
        let doc = self.snapshot();
        let tx = cmd::set_prop(&doc, id, "language", PropValue::Text(language.to_owned()));
        self.run(tx, cx)
    }
}

/// Notes where an element was drawn, for tests and for what reads the
/// frame.
fn noted(frame: &SharedFrame, note: impl Fn(&mut Frame, Bounds<Pixels>) + 'static) -> AnyElement {
    let frame = frame.clone();
    canvas(move |bounds, _, _| note(&mut frame.borrow_mut(), bounds), |_, _, _, _| {})
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element()
}

/// A small control that shows the pointing hand and takes the hover
/// and press wash.
fn pressable(element: Stateful<ui::Div>, cx: &App) -> Stateful<ui::Div> {
    element
        .relative()
        .px_2()
        .rounded(cx.theme().radius)
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .pressable(true)
        .press_tint(cx)
}

/// A code block's row: the language button over the code, and under
/// the button the list of languages while it is open. A read-only
/// editor shows the language and nothing to press.
pub(crate) fn code_block(
    block: &Block,
    key: u64,
    row: AnyElement,
    state: &Entity<EditorState>,
    frame: &SharedFrame,
    cx: &App,
) -> AnyElement {
    let id = block.id;
    let (open, read_only) = {
        let state = state.read(cx);
        (state.language_picker() == Some(id), state.is_read_only())
    };
    let label = language_label(code_language(block)).to_owned();
    let header = div().flex().flex_row().justify_end();
    let header = if read_only {
        let muted = cx.theme().muted_foreground;
        header.child(div().px_2().text_xs().text_color(muted).child(label))
    } else {
        let state = state.clone();
        let button = pressable(div().id(("code-language", key as usize)), cx)
            .child(label)
            .child(noted(frame, move |frame, bounds| {
                frame.language_buttons.insert(id, bounds);
            }))
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                cx.stop_propagation();
                state.update(cx, |state, cx| state.toggle_language_picker(id, cx));
            });
        header.child(button)
    };
    let mut column = div().flex().flex_col().gap_1().child(header);
    if open {
        let current = code_language(block).to_owned();
        let focus = state.read(cx).picker_focus();
        let (ring, popover) = (cx.theme().ring, cx.theme().popover);
        let mut list = div()
            .id(("code-languages", key as usize))
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_1()
            .p_1()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().popover);
        for (index, (label, name)) in CODE_LANGUAGES.iter().enumerate() {
            let state = state.clone();
            let choice = pressable(div().id(("code-language-choice", index)), cx)
                .when_chosen(*name == current, cx)
                // The choice the keys are on has a ring.
                .border_1()
                .border_color(if focus == Some(index) { ring } else { popover })
                .child(*label)
                .child(noted(frame, move |frame, bounds| {
                    frame.language_choices.insert(index, bounds);
                }))
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    cx.stop_propagation();
                    state.update(cx, |state, cx| state.set_code_language(id, name, cx));
                });
            list = list.child(choice);
        }
        column = column.child(list);
    }
    column.child(row).into_any_element()
}

trait Chosen {
    fn when_chosen(self, chosen: bool, cx: &App) -> Self;
}

impl Chosen for Stateful<ui::Div> {
    /// Marks the language the block has.
    fn when_chosen(self, chosen: bool, cx: &App) -> Self {
        if chosen {
            self.bg(cx.theme().accent).text_color(cx.theme().accent_foreground)
        } else {
            self
        }
    }
}

impl crate::view::EditorView {
    /// Where a code block's language button was drawn in the last
    /// frame.
    pub fn language_button_bounds(&self, id: BlockId) -> Option<Bounds<Pixels>> {
        self.frame.borrow().language_buttons.get(&id).copied()
    }

    /// Where an entry of the open list of languages was drawn, by its
    /// place in [`CODE_LANGUAGES`].
    pub fn language_choice_bounds(&self, index: usize) -> Option<Bounds<Pixels>> {
        self.frame.borrow().language_choices.get(&index).copied()
    }
}
