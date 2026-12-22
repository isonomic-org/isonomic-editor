// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Button blocks (B52): a press runs the action the block names. The
//! editor has one action of its own, `insert_template`; any other name
//! is a command of the app's, or else goes to its host.

use editor_commands::{self as cmd, Edit};
use editor_model::button::INSERT_TEMPLATE;
use editor_model::{ActionButton, Block, BlockId, Document, Selection, kinds};
use ui::component::ActiveTheme as _;
use ui::component::button::Button;
use ui::{
    AnyElement, App, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement as _,
    KeyDownEvent, MouseButton, ParentElement as _, Styled as _, div,
};

use crate::custom::CustomRows;
use crate::state::EditorState;
use crate::view::EditorView;

/// What a button with no action yet says.
pub const CHOOSE_ACTION: &str = "Choose what this does";

impl EditorState {
    /// Puts `button` in at the selection (`editor_commands::insert_button`).
    /// `false`, with nothing changed, when it is refused, or the editor is
    /// read-only or compact.
    pub fn insert_button(&mut self, button: &ActionButton, cx: &mut Context<Self>) -> bool {
        let doc = self.snapshot();
        let tx = cmd::insert_button(&doc, &self.selection, button, self.store.ids());
        self.run(tx.filter(|tx| self.offers_tx(tx)), cx)
    }

    /// Settles what the host chose into button `block`, while it still
    /// has no action.
    fn choose_action(&mut self, block: BlockId, chosen: &ActionButton, cx: &mut Context<Self>) {
        self.settle_edit(
            block,
            |edit| {
                let old = ActionButton::of(edit.document().block_ref(block)?)?;
                if !old.action.is_empty() || !cmd::button_fits(chosen) {
                    return None;
                }
                let mut edit = Edit::new();
                for (name, value) in chosen.to_props() {
                    edit = edit.set_prop(block, &name, value);
                }
                Some(edit)
            },
            cx,
        );
    }
}

impl EditorView {
    /// The one button that is selected, if just one block is.
    fn selected_button(&self, cx: &App) -> Option<BlockId> {
        let state = self.state.read(cx);
        let Selection::Blocks(blocks) = state.selection() else { return None };
        let [id] = blocks[..] else { return None };
        state.snapshot().get(id).filter(|block| block.kind.is(kinds::BUTTON)).map(|block| block.id)
    }

    /// Enter with a button selected presses it. `false` when none is.
    pub(crate) fn enter_button(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.selected_button(cx) else { return false };
        self.press_button(id, cx);
        true
    }

    /// Space with a button selected presses it, before it is typed over
    /// the block. `true` when the key was taken.
    pub(crate) fn space_button(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let stroke = &event.keystroke;
        let space = stroke.key == "space" && !stroke.modifiers.modified() && !event.is_held;
        if space && self.enter_button(cx) {
            cx.stop_propagation();
            return true;
        }
        false
    }

    /// Does what button `block` says. An action the app has a command
    /// for runs that command, with the block as its target; any other is
    /// the host's, and does nothing when the host does not know it. In a
    /// read-only editor only the host's actions run. A button with no
    /// action yet asks the host for one. `true` when something was done
    /// or asked.
    pub fn press_button(&mut self, block: BlockId, cx: &mut Context<Self>) -> bool {
        let (button, known, read_only) = {
            let state = self.state.read(cx);
            let doc = state.snapshot();
            let Some(button) = doc.block_ref(block).and_then(ActionButton::of) else {
                return false;
            };
            let known = state.commands().get(&button.action).is_some();
            (button, known, state.is_read_only())
        };
        if button.action.is_empty() {
            return self.pick_button(block, cx);
        }
        if button.action == INSERT_TEMPLATE {
            let id = button.args.as_text().filter(|id| !id.is_empty() && !read_only);
            return id.is_some_and(|id| self.fetch_template(block, id, cx));
        }
        if known {
            return self.state.update(cx, |state, cx| {
                state.run_command(&button.action, &button.args, Some(block), cx)
            });
        }
        let Some(host) = self.custom.host.clone() else { return false };
        cmd::args_fit(&button.args) && host.action(&button.action, &button.args, block, cx)
    }

    /// Asks the host what button `block`, which does nothing yet, is to
    /// do, and settles the answer into it. `false` with no host, in a
    /// read-only editor, or when it was asked already.
    fn pick_button(&mut self, block: BlockId, cx: &mut Context<Self>) -> bool {
        let Some(host) = self.custom.host.clone() else { return false };
        let asked = self.custom.media.borrow().embeds.contains_key(&block);
        if asked || self.state.read(cx).is_read_only() {
            return false;
        }
        let chosen = host.pick_button(cx);
        let task = cx.spawn(async move |this, cx| {
            let chosen = chosen.await;
            let _ = this.update(cx, |this, cx| {
                let done = this.custom.media.borrow_mut().embeds.remove(&block);
                if let Some(chosen) = chosen {
                    this.state.update(cx, |state, cx| state.choose_action(block, &chosen, cx));
                }
                cx.notify();
                drop(done);
            });
        });
        self.custom.media.borrow_mut().embeds.insert(block, task);
        true
    }
}

/// The row of button `block`. A press on the button does what it says
/// and leaves the selection; a press beside it selects the block.
pub(crate) fn button_row(
    doc: &Document,
    block: &Block,
    key: u64,
    rows: &CustomRows,
    state: &Entity<EditorState>,
    focus: &FocusHandle,
    cx: &App,
) -> AnyElement {
    let Some(button) = doc.block_ref(block.id).and_then(ActionButton::of) else {
        return div().into_any_element();
    };
    let theme = cx.theme();
    let selected = crate::unknown::is_selected(doc, state.read(cx).selection(), block.id);
    let label = match (button.label.trim(), button.action.as_str()) {
        ("", "") => CHOOSE_ACTION.to_owned(),
        ("", action) => action.to_owned(),
        (label, _) => label.to_owned(),
    };
    let (id, view, back) = (block.id, rows.view.clone(), focus.clone());
    let pressed = Button::new(("editor-button", key as usize)).outline().label(label).on_click(
        move |_, window, cx| {
            // The keyboard stays with the text.
            window.focus(&back, cx);
            if let Some(view) = &view {
                let _ = view.update(cx, |view, cx| view.press_button(id, cx));
            }
        },
    );
    let (state, focus) = (state.clone(), focus.clone());
    // A press on the button itself is not one on the row.
    let named = div()
        .debug_selector(move || format!("editor-button-{id}"))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(pressed);
    div()
        .id(("button-row", key as usize))
        .w_full()
        .min_w_0()
        .p_1()
        .flex()
        .rounded(theme.radius)
        .border_1()
        .border_color(if selected { theme.ring } else { theme.transparent })
        .child(named)
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            window.focus(&focus, cx);
            state.update(cx, |state, cx| state.select(Selection::Blocks(vec![id]), cx));
        })
        .into_any_element()
}
