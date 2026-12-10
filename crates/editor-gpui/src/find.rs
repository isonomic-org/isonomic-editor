// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding and replacing text: the matches the state holds, and the
//! bar the view shows to type what to find and what to put instead.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use editor_commands as cmd;
use editor_model::{BlockId, Selection};
use ui::base::PressableExt as _;
use ui::base::input::{InputEvent, InputState};
use ui::component::input::Input;
use ui::component::{ActiveTheme as _, PressTintExt as _};
use ui::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, Focusable as _,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _, Pixels,
    Styled as _, Window, canvas, div,
};

use crate::actions::{Cancel, FIND_CONTEXT, FindNext, FindPrevious};
use crate::{EditorState, EditorView};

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

/// What is being looked for and where it was found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Find {
    query: String,
    matches: Vec<(BlockId, Range<usize>)>,
    current: Option<usize>,
}

impl Find {
    pub fn query(&self) -> &str {
        &self.query
    }

    /// Every match, in document order.
    pub fn matches(&self) -> &[(BlockId, Range<usize>)] {
        &self.matches
    }

    /// The place among the matches of the one that is selected.
    pub fn current(&self) -> Option<usize> {
        self.current
    }
}

impl EditorState {
    /// What is being looked for, while the search is open.
    pub fn found(&self) -> Option<&Find> {
        self.find.as_ref()
    }

    /// Looks for `query`, ignoring case, and selects the first match
    /// at or after the selection. An empty query finds nothing and
    /// keeps the search open.
    pub fn find(&mut self, query: &str, cx: &mut Context<Self>) {
        // A search goes through the whole document: every cell is read.
        self.read_every_cell();
        let doc = self.snapshot();
        let matches = cmd::find_text(&doc, query);
        // The first match that does not start before the selection.
        let from = cmd::selection_ranges(&doc, &self.selection).into_iter().next();
        let order = doc.flat();
        let place = |id: BlockId| order.iter().position(|other| *other == id);
        let current = from
            .and_then(|(block, range)| {
                let at = (place(block)?, range.start);
                matches
                    .iter()
                    .position(|(id, found)| place(*id).is_some_and(|row| (row, found.start) >= at))
            })
            .or((!matches.is_empty()).then_some(0));
        self.find = Some(Find { query: query.to_owned(), matches, current });
        self.select_found(cx);
        cx.notify();
    }

    /// Selects the match after the current one, or the one before it,
    /// going round at the ends.
    pub fn find_next(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(find) = &mut self.find else { return };
        let count = find.matches.len();
        if count == 0 {
            return;
        }
        find.current = Some(match (find.current, forward) {
            (Some(at), true) => (at + 1) % count,
            (Some(at), false) => (at + count - 1) % count,
            (None, true) => 0,
            (None, false) => count - 1,
        });
        self.select_found(cx);
        cx.notify();
    }

    /// Replaces the selected match with `with`, then selects the next
    /// match after it. When the selection is not a match, it selects
    /// the next match from there and replaces nothing, so what changes
    /// has been seen first.
    pub fn replace_found(&mut self, with: &str, cx: &mut Context<Self>) -> bool {
        let Some(find) = &self.find else { return false };
        let query = find.query.clone();
        let doc = self.snapshot();
        let selected = cmd::selection_ranges(&doc, &self.selection);
        let found = find.current.and_then(|at| find.matches.get(at)).cloned();
        let Some(found) = found.filter(|found| selected.as_slice() == [found.clone()]) else {
            self.find(&query, cx);
            return false;
        };
        if !self.run(cmd::replace_matches(&doc, &[found], with), cx) {
            return false;
        }
        self.find(&query, cx);
        true
    }

    /// Replaces every match with `with`, as one undo step. Returns how
    /// many were replaced: the matches that could still be replaced,
    /// or none when the change was refused.
    pub fn replace_all_found(&mut self, with: &str, cx: &mut Context<Self>) -> usize {
        let Some(find) = &self.find else { return 0 };
        let (query, matches) = (find.query.clone(), find.matches.clone());
        let doc = self.snapshot();
        let replaced: usize =
            cmd::replaceable_matches(&doc, &matches).iter().map(|(_, ranges)| ranges.len()).sum();
        if !self.run(cmd::replace_matches(&doc, &matches, with), cx) {
            return 0;
        }
        self.find(&query, cx);
        replaced
    }

    /// Whether the search is open and the selection is its current
    /// match: a selection made by the search, not by the pointer or
    /// the keys in the text.
    pub fn selection_is_found(&self) -> bool {
        let Some(find) = &self.find else { return false };
        let Some(found) = find.current.and_then(|at| find.matches.get(at)) else {
            return false;
        };
        let doc = self.snapshot();
        cmd::selection_ranges(&doc, &self.selection).as_slice() == std::slice::from_ref(found)
    }

    /// Closes the search. The selection stays on the last match.
    pub fn end_find(&mut self, cx: &mut Context<Self>) {
        if self.find.take().is_some() {
            cx.notify();
        }
    }

    /// Looks again after the document changed. The current match is
    /// the one the selection still covers, if there is one.
    pub(crate) fn refind(&mut self) {
        let Some(find) = &self.find else { return };
        let doc = self.snapshot();
        let matches = cmd::find_text(&doc, &find.query);
        let selected = cmd::selection_ranges(&doc, &self.selection);
        let current = match selected.as_slice() {
            [one] => matches.iter().position(|found| found == one),
            _ => None,
        };
        self.find = Some(Find { query: find.query.clone(), matches, current });
    }

    /// The selected text, when the selection is a range inside one
    /// block.
    pub(crate) fn selected_text(&self) -> Option<String> {
        let doc = self.snapshot();
        if !matches!(self.selection, Selection::Text { .. }) {
            return None;
        }
        match cmd::selection_ranges(&doc, &self.selection).as_slice() {
            [(block, range)] if !range.is_empty() => {
                doc.get(*block)?.content.text().get(range.clone()).map(str::to_owned)
            }
            _ => None,
        }
    }

    fn select_found(&mut self, cx: &mut Context<Self>) {
        let found = self.find.as_ref().and_then(|find| find.matches.get(find.current?)).cloned();
        if let Some((block, range)) = found {
            self.select(Selection::range(block, range.start, range.end), cx);
        }
    }
}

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
