// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The demo builds, opens in a headless window and does what its
//! buttons say.

use std::path::PathBuf;

use embed::rating::RATING;
use embed::{Demo, SAMPLE, TICK};
use isonomic_editor::extend::FaultKind;
use isonomic_editor::ui::{self, Entity, Modifiers, TestAppContext, VisualTestContext};
use isonomic_editor::{Command, Editor};

// The test attribute expands to paths under this name.
use isonomic_editor::ui as gpui;

/// A file of this test's own in the temporary directory, removed first.
fn scratch(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("embed-{}-{name}.doc", std::process::id()));
    let _ = std::fs::remove_file(&path);
    path
}

fn open(cx: &mut TestAppContext, path: PathBuf) -> (Entity<Demo>, &mut VisualTestContext) {
    cx.update(isonomic_editor::init);
    let (demo, vcx) = cx.add_window_view(|_, cx| Demo::new(path, cx));
    let left = vcx.read(|cx| demo.read(cx).left().clone());
    vcx.update(|window, cx| left.focus(window, cx));
    draw(vcx);
    (demo, vcx)
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}

fn sides(demo: &Entity<Demo>, cx: &mut VisualTestContext) -> (Editor, Editor) {
    cx.read(|cx| (demo.read(cx).left().clone(), demo.read(cx).right().clone()))
}

fn md(editor: &Editor, cx: &mut VisualTestContext) -> String {
    cx.read(|cx| editor.markdown(cx))
}

#[test]
fn the_app_builds() {
    let app = std::path::Path::new(env!("CARGO_BIN_EXE_embed"));
    assert!(app.is_file(), "{} was built", app.display());
}

#[ui::test]
fn typing_on_one_side_shows_on_both(cx: &mut TestAppContext) {
    let (demo, cx) = open(cx, scratch("typing"));
    let (left, right) = sides(&demo, cx);
    assert_eq!(md(&left, cx), SAMPLE);
    assert_eq!(md(&right, cx), SAMPLE);
    assert_eq!(cx.read(|cx| demo.read(cx).status().to_owned()), "New document");

    cx.simulate_input("Hello: ");
    draw(cx);
    assert!(md(&left, cx).starts_with("# Hello: Shared notes"));
    assert_eq!(md(&right, cx), md(&left, cx));

    // The other way: an edit on the right reaches the left.
    cx.update(|_, cx| {
        right.run(Command::SelectAll, cx);
        right.run(Command::InsertText("Replaced".into()), cx);
    });
    draw(cx);
    assert!(md(&left, cx).starts_with("# Replaced\n"), "select all takes the block's text");
    assert_eq!(md(&right, cx), md(&left, cx));
}

#[ui::test]
fn save_then_load_puts_the_saved_document_back(cx: &mut TestAppContext) {
    let path = scratch("save");
    let (demo, cx) = open(cx, path.clone());
    let (left, right) = sides(&demo, cx);
    cx.simulate_input("Saved ");
    draw(cx);
    let saved = md(&left, cx);
    demo.update(cx, |demo, cx| demo.save(cx));
    assert!(path.is_file());
    assert!(cx.read(|cx| demo.read(cx).status().starts_with("Saved ")));

    cx.simulate_input("and then changed ");
    draw(cx);
    assert_ne!(md(&left, cx), saved);
    demo.update(cx, |demo, cx| demo.load(cx));
    draw(cx);
    assert_eq!(md(&left, cx), saved);
    assert_eq!(md(&right, cx), saved);

    // After a load the two still follow each other, both ways.
    cx.update(|_, cx| {
        left.run(Command::SelectAll, cx);
        left.run(Command::InsertText("After".into()), cx);
    });
    draw(cx);
    assert!(md(&right, cx).starts_with("# After\n"));
    cx.update(|_, cx| right.run(Command::InsertText(" load".into()), cx));
    draw(cx);
    assert!(md(&left, cx).contains(" load"), "the right side's typing reached the left");
    assert_eq!(md(&right, cx), md(&left, cx));
    let _ = std::fs::remove_file(&path);
}

#[ui::test]
fn a_saved_file_opens_and_junk_starts_a_new_document(cx: &mut TestAppContext) {
    let path = scratch("reopen");
    cx.update(isonomic_editor::init);
    let bytes = cx.update(|cx| {
        let editor = Editor::from_markdown("from disk\n", isonomic_editor::Options::new(9), cx);
        editor.save(cx).expect("saves")
    });
    std::fs::write(&path, bytes).expect("writes");
    let (demo, cx) = open(cx, path.clone());
    let (left, right) = sides(&demo, cx);
    assert_eq!(md(&left, cx), "from disk\n");
    assert_eq!(md(&right, cx), "from disk\n");
    assert!(cx.read(|cx| demo.read(cx).status().starts_with("Opened ")));

    std::fs::write(&path, b"not a document").expect("writes");
    let (other, ocx) = cx.add_window_view(|_, cx| Demo::new(path.clone(), cx));
    assert_eq!(ocx.read(|cx| other.read(cx).left().markdown(cx)), SAMPLE);
    assert!(ocx.read(|cx| other.read(cx).status().contains("not a saved document")));

    // Loading junk changes nothing and says why.
    demo.update(cx, |demo, cx| demo.load(cx));
    assert_eq!(md(&left, cx), "from disk\n");
    assert!(cx.read(|cx| demo.read(cx).status().starts_with("Not loaded")));
    let _ = std::fs::remove_file(&path);
}

#[ui::test]
fn read_only_and_dark(cx: &mut TestAppContext) {
    let (demo, cx) = open(cx, scratch("modes"));
    let (left, right) = sides(&demo, cx);
    demo.update(cx, |demo, cx| demo.toggle_read_only(cx));
    assert!(cx.read(|cx| right.is_read_only(cx)));
    cx.update(|_, cx| {
        right.run(Command::SelectAll, cx);
        right.run(Command::InsertText("refused".into()), cx);
    });
    assert_eq!(md(&right, cx), SAMPLE);
    // The read-only side still follows the other.
    cx.simulate_input("Still ");
    draw(cx);
    assert_eq!(md(&right, cx), md(&left, cx));
    demo.update(cx, |demo, cx| demo.toggle_read_only(cx));
    assert!(!cx.read(|cx| right.is_read_only(cx)));

    let dark = |cx: &mut VisualTestContext| cx.read(isonomic_editor::theme::appearance).is_dark();
    assert!(!dark(cx));
    demo.update(cx, |demo, cx| demo.toggle_dark(cx));
    draw(cx);
    assert!(dark(cx));
    demo.update(cx, |demo, cx| demo.toggle_dark(cx));
    assert!(!dark(cx));
}

#[ui::test]
fn tick_line_keeps_the_caret_where_typing_was(cx: &mut TestAppContext) {
    let (demo, cx) = open(cx, scratch("tick"));
    let (left, right) = sides(&demo, cx);
    cx.simulate_input("My ");
    draw(cx);
    demo.update(cx, |demo, cx| demo.tick(cx));
    draw(cx);
    cx.simulate_input("own ");
    draw(cx);
    let expected = format!("# {TICK}My own Shared notes\n");
    assert!(md(&left, cx).starts_with(&expected), "{}", md(&left, cx));
    assert_eq!(md(&right, cx), md(&left, cx), "the tick reached the other replica");

    // The tick is one undo step of its own.
    cx.update(|_, cx| {
        left.run(Command::Undo, cx);
        left.run(Command::Undo, cx);
    });
    draw(cx);
    assert!(md(&left, cx).starts_with("# My Shared notes\n"), "{}", md(&left, cx));
    assert_eq!(md(&right, cx), md(&left, cx));
}

#[ui::test]
fn the_tally_is_the_apps_and_its_count_stands_in_the_document(cx: &mut TestAppContext) {
    let (demo, cx) = open(cx, scratch("tally"));
    let (left, right) = sides(&demo, cx);
    // Tall enough to show the end of the sample.
    cx.simulate_resize(ui::size(ui::px(1200.0), ui::px(1600.0)));
    draw(cx);
    // Both sides are drawn, so either's button does.
    let add = cx.debug_bounds("tally-add").expect("its view drew the button");
    cx.simulate_click(add.center(), Modifiers::none());
    draw(cx);
    assert_eq!(cx.read(|cx| embed::tally::count("Visitors", cx)), 1);
    // The press left the keyboard in the tally.
    cx.simulate_keystrokes("up up down");
    draw(cx);
    assert_eq!(cx.read(|cx| embed::tally::count("Visitors", cx)), 2);
    assert!(md(&left, cx).contains("Count: 2"));
    assert_eq!(md(&right, cx), md(&left, cx), "the other replica has the text too");
    cx.update(|_, cx| {
        assert!(!left.run(Command::Undo, cx) && !right.run(Command::Undo, cx), "no undo step")
    });
}

/// The stars of the rating block on one side.
fn stars(editor: &Editor, cx: &mut VisualTestContext) -> Option<i64> {
    cx.read(|cx| {
        let doc = editor.document(cx);
        let id = doc.flat().into_iter().find(|id| doc.get(*id).unwrap().kind.as_str() == RATING)?;
        doc.block_ref(id)?.prop("stars")?.as_int()
    })
}

#[ui::test]
fn the_rating_is_drawn_by_the_apps_view_and_a_star_sets_it_on_both_sides(cx: &mut TestAppContext) {
    let (demo, cx) = open(cx, scratch("rating"));
    let (left, right) = sides(&demo, cx);
    assert_eq!(stars(&left, cx), Some(3), "the sample's rating");
    assert_eq!(stars(&right, cx), Some(3));
    let star = cx.debug_bounds("demo.rating-star-5").expect("its view drew the stars");
    cx.simulate_click(star.center(), Modifiers::none());
    draw(cx);
    assert_eq!(stars(&left, cx), Some(5));
    assert_eq!(stars(&right, cx), Some(5), "the other replica follows");
    // Only slowness may be counted, on a slow machine; never a panic.
    let sound = |editor: &Editor, cx: &ui::App| {
        editor
            .faults(cx)
            .iter()
            .all(|fault| matches!(fault.fault, FaultKind::Slow | FaultKind::Stalled))
    };
    assert!(cx.read(|cx| sound(&left, cx) && sound(&right, cx)));
    let undo = cx.update(|_, cx| left.run(Command::Undo, cx) || right.run(Command::Undo, cx));
    assert!(undo, "one undo step");
    draw(cx);
    assert_eq!(stars(&left, cx), Some(3));
}
