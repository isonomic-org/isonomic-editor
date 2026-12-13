// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A code block's language, set from the button above its code.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, markdown, open, settle};
use editor_gpui::{CODE_LANGUAGES, EditorView, Preset, language_label};
use editor_model::BlockId;
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

fn picker(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Option<BlockId> {
    view.read_with(cx, |view, cx| view.state().read(cx).language_picker())
}

fn press_button(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) {
    let button = view.read_with(cx, |view, _| view.language_button_bounds(id));
    cx.simulate_click(button.expect("the button is drawn").center(), Modifiers::none());
    settle(cx);
}

#[ui::test]
fn the_button_opens_the_languages_and_one_sets_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "Above\n\n```rust\nfn main() {}\n```\n");
    let code = blocks(&view, cx)[1];
    assert_eq!(language_label("rust"), "Rust");
    assert_eq!(language_label("cobol"), "cobol", "a name the list lacks shows as it is");

    press_button(&view, code, cx);
    assert_eq!(picker(&view, cx), Some(code));
    let python = CODE_LANGUAGES.iter().position(|(_, name)| *name == "python").unwrap();
    let choice = view.read_with(cx, |view, _| view.language_choice_bounds(python));
    cx.simulate_click(choice.expect("the list is drawn").center(), Modifiers::none());
    settle(cx);
    assert_eq!(picker(&view, cx), None, "choosing closes the list");
    assert_eq!(markdown(&view, cx), "Above\n\n```python\nfn main() {}\n```\n");

    // One undo step.
    keys(cx, "secondary-z");
    assert_eq!(markdown(&view, cx), "Above\n\n```rust\nfn main() {}\n```\n");

    // A second press, or Escape, closes the list and changes nothing.
    press_button(&view, code, cx);
    press_button(&view, code, cx);
    assert_eq!(picker(&view, cx), None);
    press_button(&view, code, cx);
    keys(cx, "escape");
    assert_eq!(picker(&view, cx), None);

    // Plain text is the default and has no name.
    press_button(&view, code, cx);
    let choice = view.read_with(cx, |view, _| view.language_choice_bounds(0));
    cx.simulate_click(choice.unwrap().center(), Modifiers::none());
    settle(cx);
    assert_eq!(markdown(&view, cx), "Above\n\n```\nfn main() {}\n```\n");
}

#[ui::test]
fn a_read_only_editor_shows_the_language_with_nothing_to_press(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "```rust\nfn main() {}\n```\n");
    let code = blocks(&view, cx)[0];
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.set_preset(Preset::ReadOnly, cx));
    });
    settle(cx);
    assert!(view.read_with(cx, |view, _| view.language_button_bounds(code)).is_none());
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.toggle_language_picker(code, cx));
    });
    assert_eq!(picker(&view, cx), None);
}

#[ui::test]
fn a_code_highlighter_is_installed(cx: &mut TestAppContext) {
    let (_view, cx) = open(cx, "```rust\nfn main() {}\n```\n");
    // The component library colors a code block by the language the
    // block keeps once a highlighter is installed; the editor builds it
    // with one, so every block of a known language is colored (see `nodes.rs` for the language each block hands on).
    let installed =
        cx.update(|_, cx| ui::base::TextViewDefaults::global(cx).has_code_block_highlighter());
    assert!(installed, "a code highlighter is installed");
}
