// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Presets: a full page, a compact composer and a read-only document.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, markdown, open, selection, settle, type_text};
use std::cell::RefCell;
use std::rc::Rc;

use editor_gpui::{EditorEvent, EditorView, PasteNotice, Preset, SubmitPolicy};
use editor_model::{BlockId, Position, Selection};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

fn set(view: &Entity<EditorView>, preset: Preset, cx: &mut VisualTestContext) {
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.set_preset(preset, cx)));
    settle(cx);
}

/// Presses where a row's handle would be, left of its text.
fn press_handle(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) -> bool {
    let text = view.read_with(cx, |view, _| view.caret_point(Position::new(id, 0))).unwrap();
    cx.simulate_click(text + point(px(-12.), px(8.)), Modifiers::none());
    settle(cx);
    view.read_with(cx, |view, cx| view.state().read(cx).block_menu().is_some())
}

fn menu_titles(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<&'static str> {
    view.read_with(cx, |view, cx| {
        let state = view.state().read(cx);
        state.insert_menu().map(|menu| menu.entries.iter().map(|e| e.title).collect())
    })
    .unwrap_or_default()
}

#[ui::test]
fn a_compact_editor_offers_fewer_blocks_and_submits(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "hello\n");
    let state = view.read_with(cx, |view, _| view.state().clone());
    assert_eq!(state.read_with(cx, |state, _| state.preset()), Preset::Document);
    keys(cx, "end enter");
    type_text(cx, "/");
    let all = menu_titles(&view, cx);
    keys(cx, "escape backspace backspace");

    set(&view, Preset::Compact, cx);
    assert_eq!(state.read_with(cx, |state, _| state.submit_policy()), SubmitPolicy::Submit);
    keys(cx, "shift-enter");
    type_text(cx, "/");
    let offered = menu_titles(&view, cx);
    assert!(offered.len() < all.len(), "{offered:?} of {all:?}");
    assert!(!offered.iter().any(|title| title.starts_with("Heading")), "{offered:?}");
    assert!(offered.contains(&"Quote"), "{offered:?}");
    keys(cx, "escape backspace");

    // Neither the input rule nor the key makes a heading; a list is fine.
    type_text(cx, "# a");
    assert_eq!(markdown(&view, cx), "hello\n\n# a\n", "kept as text");
    let word = if cfg!(target_os = "macos") { "cmd-alt" } else { "ctrl-alt" };
    keys(cx, &format!("{word}-1"));
    assert_eq!(markdown(&view, cx), "hello\n\n# a\n", "no heading from the key");
    keys(cx, "home");
    keys(cx, "shift-end backspace");
    type_text(cx, "- item");
    assert_eq!(markdown(&view, cx), "hello\n\n- item\n");

    // No handle and no block menu.
    let first = blocks(&view, cx)[0];
    assert!(!press_handle(&view, first, cx), "no block menu");

    // Back to a document, and the handle opens it again.
    set(&view, Preset::Document, cx);
    assert_eq!(state.read_with(cx, |state, _| state.submit_policy()), SubmitPolicy::Newline);
    assert!(press_handle(&view, first, cx));
}

#[ui::test]
fn a_read_only_editor_selects_and_changes_nothing(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "hello world\n");
    let id = blocks(&view, cx)[0];
    keys(cx, "document-start shift-end");
    settle(cx);
    assert!(view.read_with(cx, |view, _| view.format_toolbar_bounds()).is_some());
    keys(cx, "document-end");
    set(&view, Preset::ReadOnly, cx);
    assert!(view.read_with(cx, |view, cx| view.state().read(cx).is_read_only()));

    type_text(cx, "x");
    keys(cx, "enter backspace");
    assert_eq!(markdown(&view, cx), "hello world\n");

    // The selection moves, and no toolbar floats over it.
    keys(cx, "document-start shift-end");
    settle(cx);
    let end = Position::new(id, "hello world".len());
    assert_eq!(selection(&view, cx), Selection::Text { anchor: Position::new(id, 0), head: end });
    assert!(view.read_with(cx, |view, _| view.format_toolbar_bounds()).is_none());
    assert!(!press_handle(&view, id, cx), "no block menu");

    set(&view, Preset::Document, cx);
    keys(cx, "document-end");
    type_text(cx, "!");
    assert_eq!(markdown(&view, cx), "hello world!\n");
}

#[ui::test]
fn a_compact_paste_is_held_to_the_types_it_offers(app: &mut TestAppContext) {
    let pasted = "# Title\n\n---\n\n- item\n\n> quoted\n";
    let paste = |view: &Entity<EditorView>, payload: Option<String>, cx: &mut VisualTestContext| {
        view.update(cx, |view, cx| {
            view.state().update(cx, |s, cx| s.paste_with_payload(pasted, payload.as_deref(), cx))
        });
        settle(cx);
    };
    // A full page keeps every type pasted into it.
    let (view, cx) = open(app, "x\n");
    keys(cx, "end");
    paste(&view, None, cx);
    assert_eq!(markdown(&view, cx), "x\n\n# Title\n\n---\n\n- item\n\n> quoted\n");

    // A compact one makes paragraphs of the types it does not offer and
    // leaves out a divider, which has no text; a list and a quote it
    // offers stay. The typed payload is held the same way.
    let copied = view.read_with(cx, |view, cx| {
        let state = view.state().read(cx);
        let doc = state.snapshot();
        let all = Selection::Blocks(doc.root()[1..].to_vec());
        editor_formats::to_json_string(&editor_commands::copy_fragment(&doc, &all).unwrap())
    });
    for payload in [None, Some(copied)] {
        let (view, cx) = open(app, "x\n");
        set(&view, Preset::Compact, cx);
        keys(cx, "end");
        paste(&view, payload, cx);
        assert_eq!(markdown(&view, cx), "x\n\nTitle\n\n- item\n\n> quoted\n");
        keys(cx, "secondary-z");
        assert_eq!(markdown(&view, cx), "x\n", "one undo step");
    }
}

/// What the state reports while `run` goes on.
fn heard(
    view: &Entity<EditorView>,
    cx: &mut VisualTestContext,
    run: impl FnOnce(&mut VisualTestContext),
) -> Vec<EditorEvent> {
    let state = view.read_with(cx, |view, _| view.state().clone());
    let log: Rc<RefCell<Vec<EditorEvent>>> = Rc::default();
    let into = log.clone();
    let subscription = cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &EditorEvent, _| into.borrow_mut().push(event.clone()))
    });
    run(cx);
    drop(subscription);
    log.take()
}

#[ui::test]
fn a_held_paste_says_what_it_left_out_and_changed(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "x\n");
    let notices = |events: Vec<EditorEvent>| -> Vec<PasteNotice> {
        events
            .into_iter()
            .filter_map(|event| match event {
                EditorEvent::PasteHeld(notice) => Some(notice),
                _ => None,
            })
            .collect()
    };
    let paste = |text: &'static str| {
        let view = view.clone();
        move |cx: &mut VisualTestContext| {
            view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.paste(text, cx)));
            settle(cx);
        }
    };
    // A full page takes it all and says nothing.
    keys(cx, "end");
    let said = notices(heard(&view, cx, paste("# Title\n\n---\n\nend\n")));
    assert_eq!(said, []);
    keys(cx, "secondary-z");

    set(&view, Preset::Compact, cx);
    keys(cx, "end");
    let said = notices(heard(&view, cx, paste("# Title\n\n---\n\n> kept\n")));
    let want = PasteNotice::Held {
        left_out: vec!["divider".to_owned()],
        changed: vec!["heading".to_owned()],
    };
    assert_eq!(said, [want]);
    assert_eq!(markdown(&view, cx), "x\n\nTitle\n\n> kept\n");

    // Over the paste limit nothing goes in, and that is said too.
    let before = markdown(&view, cx);
    let huge: &'static str = Box::leak("a".repeat((16 << 20) + 1).into_boxed_str());
    let said = notices(heard(&view, cx, paste(huge)));
    assert!(matches!(said[..], [PasteNotice::TooLarge { bytes, .. }] if bytes == huge.len()));
    assert_eq!(markdown(&view, cx), before);
}
