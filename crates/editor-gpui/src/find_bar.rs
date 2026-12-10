// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The search bar: where what to find and what to put instead are
//! typed, with the count of matches and the replace buttons.

use std::cell::RefCell;
use std::rc::Rc;

use ui::base::PressableExt as _;
use ui::base::input::{InputEvent, InputState};
use ui::component::input::Input;
use ui::component::{ActiveTheme as _, PressTintExt as _};
use ui::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, Focusable as _,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _, Pixels,
    Styled as _, Window, canvas, div,
};

use crate::EditorView;
use crate::actions::{Cancel, FIND_CONTEXT, FindNext, FindPrevious};

/// A button of the search bar that replaces what was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplaceButton {
    /// Replace the selected match and go to the next.
    One = 0,
    /// Replace every match, as one undo step.
    All = 1,
}

/// The replace buttons, in order, with their labels.
pub const REPLACE_BUTTONS: [(ReplaceButton, &str); 2] =
    [(ReplaceButton::One, "Replace"), (ReplaceButton::All, "Replace all")];

/// Where each replace button was drawn in the last frame.
pub(crate) type ReplaceDrawn = Rc<RefCell<[Option<Bounds<Pixels>>; 2]>>;

impl EditorView {
    /// Opens the search bar, or goes back to it, with the selected
    /// text in it when the selection lies within one block.
    pub(crate) fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = match &self.find_input {
            Some(input) => input.clone(),
            None => {
                let input = cx.new(|cx| InputState::new(window, cx).placeholder("Find"));
                cx.subscribe_in(&input, window, Self::find_typed).detach();
                self.find_input = Some(input.clone());
                input
            }
        };
        if self.replace_input.is_none() {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder("Replace with"));
            cx.subscribe_in(&input, window, Self::replace_typed).detach();
            self.replace_input = Some(input);
        }
        let seed = self.state.read(cx).selected_text();
        let query = match seed {
            Some(seed) => seed,
            None => input.read(cx).value().to_string(),
        };
        // What is in the bar is selected, so typing replaces it.
        input.update(cx, |input, cx| {
            input.set_value(query.clone(), window, cx);
            input.select_all(window, cx);
        });
        self.state.update(cx, |state, cx| state.find(&query, cx));
        input.focus_handle(cx).focus(window, cx);
    }

    /// Closes the search bar and gives the keyboard back to the text.
    pub(crate) fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| state.end_find(cx));
        window.focus(&self.focus, cx);
    }

    fn find_typed(
        &mut self,
        input: &Entity<InputState>,
        event: &InputEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => {
                let query = input.read(cx).value().to_string();
                self.state.update(cx, |state, cx| {
                    if state.found().is_some_and(|find| find.query() != query) {
                        state.find(&query, cx);
                    }
                });
            }
            InputEvent::PressEnter { shift, .. } => {
                self.state.update(cx, |state, cx| state.find_next(!shift, cx));
            }
            InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    fn replace_typed(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let InputEvent::PressEnter { .. } = event {
            self.press_replace_button(ReplaceButton::One, cx);
        }
    }

    /// What the replace field holds.
    pub fn replacement(&self, cx: &App) -> String {
        self.replace_input
            .as_ref()
            .map(|input| input.read(cx).value().to_string())
            .unwrap_or_default()
    }

    /// Puts `text` in the replace field, as typing there would.
    pub fn set_replacement(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(input) = &self.replace_input {
            input.update(cx, |input, cx| input.set_value(text.to_owned(), window, cx));
        }
    }

    /// Gives the keyboard to the replace field, as a click in it would.
    /// Does nothing while the search bar is closed.
    pub fn focus_replacement(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = self.state.read(cx).found().is_some();
        if let Some(input) = self.replace_input.as_ref().filter(|_| open) {
            input.focus_handle(cx).focus(window, cx);
        }
    }

    /// Where a replace button was drawn in the last frame.
    pub fn replace_button_bounds(&self, button: ReplaceButton) -> Option<Bounds<Pixels>> {
        self.replace_drawn.borrow()[button as usize]
    }

    /// Does what a replace button does, with what the replace field
    /// holds.
    pub fn press_replace_button(&mut self, button: ReplaceButton, cx: &mut Context<Self>) {
        let with = self.replacement(cx);
        self.state.update(cx, |state, cx| match button {
            ReplaceButton::One => {
                state.replace_found(&with, cx);
            }
            ReplaceButton::All => {
                state.replace_all_found(&with, cx);
            }
        });
    }

    /// The replace buttons, each with the pointing hand and the hover
    /// and press wash, and a note of where it was drawn.
    fn replace_buttons(&self, cx: &mut Context<Self>) -> impl Iterator<Item = AnyElement> + use<> {
        let radius = cx.theme().radius;
        let buttons = REPLACE_BUTTONS.map(|(button, label)| {
            let drawn = self.replace_drawn.clone();
            div()
                .id(("replace-button", button as usize))
                .relative()
                .px_2()
                .py_1()
                .text_sm()
                .rounded(radius)
                .pressable(true)
                .press_tint(cx)
                .child(label)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.press_replace_button(button, cx);
                    }),
                )
                .child(
                    canvas(
                        move |bounds, _, _| drawn.borrow_mut()[button as usize] = Some(bounds),
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                )
                .into_any_element()
        });
        buttons.into_iter()
    }

    /// The search bar, while the search is open.
    pub(crate) fn find_bar(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        *self.replace_drawn.borrow_mut() = [None, None];
        let find = self.state.read(cx).found()?;
        let input = self.find_input.as_ref()?;
        let count = match (find.current(), find.matches().len()) {
            (_, 0) if find.query().is_empty() => String::new(),
            (_, 0) => "No matches".to_owned(),
            (Some(at), total) => format!("{} of {total}", at + 1),
            (None, total) => format!("{total} found"),
        };
        // Rows still being read may hold more.
        let count = match find.complete() {
            true => count,
            false if count.is_empty() => count,
            false if find.matches().is_empty() => "Searching".to_owned(),
            false => format!("{count}, searching"),
        };
        let replace = self.replace_input.clone()?;
        let buttons = self.replace_buttons(cx);
        let theme = cx.theme();
        Some(
            div()
                .absolute()
                .top_2()
                .right_4()
                .flex()
                .items_center()
                .gap_2()
                .p_1()
                .pr_3()
                .rounded(theme.radius)
                .border_1()
                .border_color(theme.border)
                .bg(theme.popover)
                .shadow_md()
                .occlude()
                .key_context(FIND_CONTEXT)
                .on_action(cx.listener(|this, _: &Cancel, window, cx| this.close_find(window, cx)))
                .on_action(cx.listener(|this, _: &FindNext, _, cx| {
                    this.state.update(cx, |state, cx| state.find_next(true, cx))
                }))
                .on_action(cx.listener(|this, _: &FindPrevious, _, cx| {
                    this.state.update(cx, |state, cx| state.find_next(false, cx))
                }))
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        this.close_find(window, cx);
                        cx.stop_propagation();
                    }
                }))
                .child(div().w_48().child(Input::new(input).appearance(false)))
                .child(div().text_sm().text_color(theme.muted_foreground).child(count))
                .child(div().w_40().child(Input::new(&replace).appearance(false)))
                .children(buttons),
        )
    }
}
