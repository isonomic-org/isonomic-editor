// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An app's keys and input rules: a key runs a command, one of a type
//! only in its blocks and on them; the editor's own bindings come
//! first; a read-only editor runs none. A typed prefix turns a
//! paragraph into the app's type, one undo step.

extern crate ui as gpui;

mod common;

use std::sync::Arc;

use common::{blocks, keys, markdown, settle, type_text};
use editor_blocks::{BlockSpec, Specs};
use editor_commands::InputRule;
use editor_gpui::extend::{AppKeys, BlockCommand, CommandCx, Commands, Edit, KeyError};
use editor_gpui::{EditorState, EditorView, Preset};
use editor_model::{
    BlockId, BlockKind, BlockSchema, ChildPolicy, ContentKind, PropValue, Selection,
};
use ui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};

const NOTE: &str = "acme.note";
const RULE: &str = "acme.rule";

struct Type(&'static str, ContentKind, &'static str);

impl BlockSpec for Type {
    fn name(&self) -> &'static str {
        self.0
    }

    fn schema(&self) -> BlockSchema {
        BlockSchema::new(self.0, self.1, ChildPolicy::None)
    }

    fn rules(&self) -> Vec<InputRule> {
        vec![InputRule::new(self.2, self.0)]
    }
}

/// Appends its argument to the end of the target block, or of the
/// first block when it has none.
struct Append;

impl BlockCommand for Append {
    fn name(&self) -> &str {
        "acme.append"
    }

    fn run(&self, cx: &mut CommandCx<'_>, args: &PropValue) -> Option<Edit> {
        let doc = cx.document();
        let id = cx.target().or_else(|| doc.children(None).first().copied())?;
        let at = doc.get(id)?.content.text().len();
        Some(Edit::new().replace_text(id, at..at, args.as_text()?))
    }
}

fn open<'a>(
    cx: &'a mut TestAppContext,
    text: &str,
) -> (Entity<EditorView>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        editor_gpui::init(cx);
    });
    let specs = Specs::with(vec![
        Box::new(Type(NOTE, ContentKind::Inline, "!! ")),
        Box::new(Type(RULE, ContentKind::None, ":::")),
    ])
    .unwrap();
    let keys = AppKeys::new(vec![
        ("ctrl-shift-p", None, "acme.append".into(), PropValue::Text("+".into())),
        ("ctrl-shift-p", Some(BlockKind::new(NOTE)), "acme.append".into(), "*".into()),
        // The editor binds this one; it never reaches the app.
        (
            if cfg!(target_os = "macos") { "cmd-b" } else { "ctrl-b" },
            None,
            "acme.append".into(),
            "!".into(),
        ),
    ])
    .unwrap();
    let commands = Commands::new(vec![Arc::new(Append)]).unwrap();
    let text = text.to_owned();
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| {
            let mut state = EditorState::from_markdown_with(specs, &text, 1, cx);
            state.set_commands(commands);
            state
        });
        let mut view = EditorView::new(state, cx);
        view.set_keys(keys);
        let focus = view.focus_handle(cx);
        window.focus(&focus, cx);
        view
    });
    settle(vcx);
    (view, vcx)
}

fn kinds(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<String> {
    view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        doc.flat().iter().map(|id| doc.get(*id).unwrap().kind.as_str().to_owned()).collect()
    })
}

fn select(view: &Entity<EditorView>, cx: &mut VisualTestContext, at: Selection) {
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.select(at, cx)));
    settle(cx);
}

#[ui::test]
fn a_typed_prefix_turns_a_paragraph_into_the_apps_type(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "");
    type_text(cx, "!! ");
    assert_eq!(kinds(&view, cx), [NOTE]);
    type_text(cx, "hi");
    let note: BlockId = blocks(&view, cx)[0];
    let text = view.read_with(cx, |view, cx| {
        view.state().read(cx).snapshot().get(note).unwrap().content.text().to_owned()
    });
    assert_eq!(text, "hi", "the prefix went");
    keys(cx, "secondary-z");
    keys(cx, "secondary-z");
    assert_eq!(kinds(&view, cx), ["paragraph"], "the rule was its own undo step");

    // A type without text takes it only when the prefix is all there
    // is, with a paragraph after it for the caret.
    // A type without text takes no prefix with text after the caret.
    keys(cx, "secondary-a backspace");
    type_text(cx, "x");
    keys(cx, "home");
    type_text(cx, ":::");
    assert_eq!(kinds(&view, cx), ["paragraph"]);
    keys(cx, "secondary-a backspace");
    type_text(cx, ":::");
    assert_eq!(kinds(&view, cx), [RULE, "paragraph"]);
    keys(cx, "secondary-z");
    assert_eq!(kinds(&view, cx), ["paragraph"], "one undo step");
}

#[ui::test]
fn keys_run_commands_and_a_types_key_comes_first(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "alpha\n\nbeta\n");
    let ids = blocks(&view, cx);
    select(&view, cx, Selection::caret(ids[0], 0));
    keys(cx, "ctrl-shift-p");
    assert!(markdown(&view, cx).starts_with("alpha+\n"), "{}", markdown(&view, cx));

    // In a note, the note's key, on the note.
    let note = blocks(&view, cx)[1];
    select(&view, cx, Selection::caret(note, 0));
    type_text(cx, "!! ");
    assert_eq!(kinds(&view, cx), ["paragraph", NOTE]);
    keys(cx, "ctrl-shift-p");
    let text = view.read_with(cx, |view, cx| {
        view.state().read(cx).snapshot().get(note).unwrap().content.text().to_owned()
    });
    assert_eq!(text, "beta*");

    // The editor's own binding wins.
    select(&view, cx, Selection::range(ids[0], 0, 5));
    keys(cx, "secondary-b");
    assert!(markdown(&view, cx).starts_with("**alpha**+\n"), "{}", markdown(&view, cx));

    // A read-only editor runs no key.
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.set_preset(Preset::ReadOnly, cx)));
    select(&view, cx, Selection::caret(ids[0], 0));
    keys(cx, "ctrl-shift-p");
    assert!(markdown(&view, cx).starts_with("**alpha**+\n"));
}

#[test]
fn keys_that_typing_would_reach_or_that_repeat_are_refused() {
    let key = |keystroke| (keystroke, None, "acme.append".to_owned(), PropValue::Null);
    assert_eq!(AppKeys::new(vec![key("p")]).err(), Some(KeyError::Unmodified("p".into())));
    assert_eq!(
        AppKeys::new(vec![key("shift-p")]).err(),
        Some(KeyError::Unmodified("shift-p".into()))
    );
    assert_eq!(
        AppKeys::new(vec![key("ctrl-p"), key("ctrl-p")]).err(),
        Some(KeyError::Twice("ctrl-p".into()))
    );
    // Alt, and Control with Alt, type characters on many layouts.
    for typing in ["alt-p", "ctrl-alt-p", "alt-shift-p"] {
        assert_eq!(
            AppKeys::new(vec![key(typing)]).err(),
            Some(KeyError::Unmodified(typing.into()))
        );
    }
    assert!(AppKeys::new(vec![key("ctrl-p"), key("ctrl-shift-p")]).is_ok());
}
