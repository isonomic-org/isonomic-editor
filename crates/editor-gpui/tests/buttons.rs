// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Button blocks in a headless window (B52): what a press runs, by
//! pointer and by key.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use common::{blocks, keys, markdown, open, selection, settle, type_text};
use editor_commands::{BlockCommand, CommandCx, Commands, Edit};
use editor_gpui::host::{Host, HostFuture, Hosted};
use editor_gpui::{EditorView, Preset};
use editor_model::button::INSERT_TEMPLATE;
use editor_model::{ActionButton, BlockId, PropValue, Selection, kinds};
use ui::{App, Entity, Modifiers, TestAppContext, VisualTestContext};

/// Writes its argument after its target.
struct Note;

impl BlockCommand for Note {
    fn name(&self) -> &str {
        "acme.note"
    }

    fn run(&self, cx: &mut CommandCx<'_>, args: &PropValue) -> Option<Edit> {
        let index = cx.document().index_in_parent(cx.target()?)? + 1;
        let id = cx.new_id();
        let edit = Edit::new();
        Some(edit.insert_block(None, index, id, "paragraph", Default::default(), args.as_text()?))
    }
}

#[derive(Default)]
struct Log {
    actions: RefCell<Vec<(String, PropValue, BlockId)>>,
    gives: RefCell<Option<ActionButton>>,
    template: RefCell<Option<Vec<u8>>>,
}

struct Fake(Rc<Log>);

impl Host for Fake {
    fn action(&self, name: &str, args: &PropValue, block: BlockId, _: &mut App) -> bool {
        assert_ne!(name, "panics", "the host fails on purpose");
        self.0.actions.borrow_mut().push((name.to_owned(), args.clone(), block));
        true
    }

    fn pick_button(&self, _: &mut App) -> HostFuture<Option<ActionButton>> {
        let gives = self.0.gives.borrow().clone();
        Box::pin(async move { gives })
    }

    fn template(&self, id: &str, _: &mut App) -> HostFuture<Option<Vec<u8>>> {
        assert_eq!(id, "t1");
        let bytes = self.0.template.borrow().clone();
        Box::pin(async move { bytes })
    }
}

fn hosted(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Rc<Log> {
    let log = Rc::<Log>::default();
    let host = Hosted::new(Fake(log.clone()));
    view.update(cx, |view, cx| {
        view.set_host(Some(host), cx);
        view.state().update(cx, |state, _| {
            state.set_commands(Commands::new(vec![Arc::new(Note)]).unwrap());
        });
    });
    settle(cx);
    log
}

/// Puts `button` in after the caret's block; the selection stays there.
fn put(view: &Entity<EditorView>, button: ActionButton, cx: &mut VisualTestContext) -> BlockId {
    let state = view.read_with(cx, |view, _| view.state().clone());
    let before = selection(view, cx);
    assert!(state.update(cx, |state, cx| state.insert_button(&button, cx)));
    let doc = state.read_with(cx, |state, _| state.snapshot());
    let made = |id: &BlockId| doc.get(*id).unwrap().kind.is(kinds::BUTTON);
    let id = doc.flat().into_iter().find(made).unwrap();
    state.update(cx, |state, cx| state.select(before, cx));
    settle(cx);
    id
}

fn press(id: BlockId, cx: &mut VisualTestContext) {
    let name: &'static str = format!("editor-button-{id}").leak();
    let at = cx.debug_bounds(name).expect("the button is drawn").center();
    cx.simulate_click(at, Modifiers::none());
    settle(cx);
}

#[ui::test]
fn a_press_runs_the_apps_command_on_the_block(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "text\n");
    let log = hosted(&view, cx);
    let id = put(&view, ActionButton::new("Note it", "acme.note").args("noted"), cx);
    let before = selection(&view, cx);
    press(id, cx);
    let after = blocks(&view, cx);
    assert_eq!(after[1], id);
    assert_eq!(after.len(), 4, "{}", markdown(&view, cx));
    assert!(log.actions.borrow().is_empty(), "a command is not the host's");
    assert_eq!(selection(&view, cx), before, "a press leaves the selection");
    keys(cx, "secondary-z");
    assert_eq!(blocks(&view, cx).len(), 3, "one undo step");
    type_text(cx, "more ");
    let now = markdown(&view, cx);
    assert!(now.starts_with("more text"), "and the keyboard: {now}");
}

#[ui::test]
fn enter_and_space_press_the_selected_button(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "text\n");
    let log = hosted(&view, cx);
    let id = put(&view, ActionButton::new("Send", "send").args(7), cx);
    let before = markdown(&view, cx);
    view.update(cx, |view, cx| {
        view.state().update(cx, |s, cx| s.select(Selection::Blocks(vec![id]), cx))
    });
    keys(cx, "enter space");
    let pressed = ("send".to_owned(), PropValue::Int(7), id);
    assert_eq!(*log.actions.borrow(), [pressed.clone(), pressed]);
    assert_eq!(markdown(&view, cx), before, "neither key edits");

    // A read-only editor runs the host's actions and nothing else.
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.set_preset(Preset::ReadOnly, cx)));
    settle(cx);
    press(id, cx);
    assert_eq!(log.actions.borrow().len(), 3);
}

#[ui::test]
fn a_read_only_editor_runs_no_command_and_inserts_nothing(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "text\n");
    let log = hosted(&view, cx);
    log.template.replace(Some(b"never read".to_vec()));
    let note = put(&view, ActionButton::new("Note", "acme.note").args("noted"), cx);
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.set_preset(Preset::ReadOnly, cx)));
    let before = markdown(&view, cx);
    press(note, cx);
    assert_eq!(markdown(&view, cx), before);
    assert!(log.actions.borrow().is_empty());
}

#[ui::test]
fn insert_template_puts_it_in_below_the_button(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "text\n");
    let log = hosted(&view, cx);
    let saved = view.read_with(cx, |view, cx| {
        let state = view.state().read(cx);
        state.fragment(&state.snapshot().flat())
    });
    log.template.replace(saved);
    let id = put(&view, ActionButton::new("Add a row", INSERT_TEMPLATE).args("t1"), cx);
    let count = blocks(&view, cx).len();
    press(id, cx);
    press(id, cx);
    let all = blocks(&view, cx);
    assert_eq!(all.len(), count + 2);
    assert_eq!(all[1], id, "each goes in right below");
    assert!(log.actions.borrow().is_empty());
}

#[ui::test]
fn an_action_nobody_knows_or_that_panics_does_nothing(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "text\n");
    let id = put(&view, ActionButton::new("Go", "unknown"), cx);
    let before = markdown(&view, cx);
    press(id, cx);
    assert_eq!(markdown(&view, cx), before);

    let (view, cx) = open(cx, "text\n");
    hosted(&view, cx);
    let id = put(&view, ActionButton::new("Go", "panics"), cx);
    let before = markdown(&view, cx);
    press(id, cx);
    assert_eq!(markdown(&view, cx), before);
    assert!(!view.read_with(cx, |view, _| view.faults()).is_empty(), "the fault is told");
}

#[ui::test]
fn a_button_with_no_action_asks_the_host_for_one(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "");
    let log = hosted(&view, cx);
    let state = view.read_with(cx, |view, _| view.state().clone());
    let id = {
        let made = state.update(cx, |state, cx| {
            let mut made = None;
            state.apply_edit(
                None,
                |edit| {
                    let id = edit.new_id();
                    made = Some(id);
                    let props = Default::default();
                    Some(Edit::new().insert_block(None, 0, id, kinds::BUTTON, props, ""))
                },
                cx,
            );
            made
        });
        settle(cx);
        made.unwrap()
    };
    press(id, cx);
    assert!(log.actions.borrow().is_empty());
    log.gives.replace(Some(ActionButton::new("Send", "send")));
    press(id, cx);
    let doc = state.read_with(cx, |state, _| state.snapshot());
    let button = ActionButton::of(doc.block_ref(id).unwrap()).unwrap();
    assert_eq!(button, ActionButton::new("Send", "send"));
    press(id, cx);
    assert_eq!(log.actions.borrow().len(), 1);
}
