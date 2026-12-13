// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The embedding surface, as an app uses it.

extern crate ui as gpui;

use std::cell::RefCell;
use std::rc::Rc;

use isonomic_editor::model::Selection;
use isonomic_editor::theme::{self, Appearance};
use isonomic_editor::{Change, Command, Editor, Error, Mark, Mode, Options};
use ui::{App, Subscription, TestAppContext};

fn setup(cx: &mut TestAppContext) {
    cx.update(isonomic_editor::init);
}

/// Every change an editor sends, from now on.
fn listen(editor: &Editor, cx: &mut TestAppContext) -> (Rc<RefCell<Vec<Change>>>, Subscription) {
    let heard: Rc<RefCell<Vec<Change>>> = Rc::default();
    let log = heard.clone();
    let subscription = cx.update(|cx| {
        editor.subscribe(cx, move |_, change, _| log.borrow_mut().push(change.clone()))
    });
    cx.run_until_parked();
    (heard, subscription)
}

fn md(editor: &Editor, cx: &mut TestAppContext) -> String {
    cx.read(|cx| editor.markdown(cx))
}

#[ui::test]
fn save_and_open_give_the_same_document(cx: &mut TestAppContext) {
    setup(cx);
    let a = cx
        .update(|cx| Editor::from_markdown("# Title\n\nSome **bold** text\n", Options::new(1), cx));
    let bytes = cx.read(|cx| a.save(cx)).expect("saves");
    let b = cx.update(|cx| Editor::open(&bytes, Options::new(2), cx)).expect("opens");
    assert_eq!(md(&a, cx), "# Title\n\nSome **bold** text\n");
    assert_eq!(md(&b, cx), md(&a, cx));
    assert_eq!(cx.read(|cx| b.json(cx)), cx.read(|cx| a.json(cx)));
    assert_eq!(cx.read(|cx| b.plain_text(cx)), "Title\nSome bold text\n");
    assert!(cx.read(|cx| b.html(cx)).contains("<strong>bold</strong>"));

    let empty = cx.update(|cx| Editor::new(Options::new(3), cx));
    assert_eq!(cx.read(|cx| empty.document(cx)).flat().len(), 1, "one empty paragraph");
}

#[ui::test]
fn bytes_that_are_not_a_document_are_refused(cx: &mut TestAppContext) {
    setup(cx);
    for bytes in [&b""[..], b"not a document", &[0xff; 64]] {
        let opened = cx.update(|cx| Editor::open(bytes, Options::new(1), cx));
        assert!(matches!(opened, Err(Error::Open(_))));
    }
    let a = cx.update(|cx| Editor::from_markdown("kept\n", Options::new(1), cx));
    let (heard, _s) = listen(&a, cx);
    assert!(matches!(cx.update(|cx| a.load(b"junk", 5, cx)), Err(Error::Open(_))));
    assert!(matches!(cx.update(|cx| a.apply_update(b"junk", cx)), Err(Error::Update(_))));
    let bad = isonomic_editor::Version::from_bytes(vec![0xff, 0x01]);
    assert!(matches!(cx.read(|cx| a.updates_since(&bad, cx)), Err(Error::Update(_))));
    cx.run_until_parked();
    assert_eq!(md(&a, cx), "kept\n");
    assert!(heard.borrow().is_empty(), "a refused call sends nothing");
}

#[ui::test]
fn commands_edit_undo_and_report(cx: &mut TestAppContext) {
    setup(cx);
    let a = cx.update(|cx| Editor::from_markdown("hello\n", Options::new(1), cx));
    let (heard, _s) = listen(&a, cx);
    cx.update(|cx| {
        a.run(Command::SelectAll, cx);
        a.run(Command::ToggleMark(Mark::Bold), cx);
    });
    cx.run_until_parked();
    assert_eq!(md(&a, cx), "**hello**\n");
    assert_eq!(*heard.borrow(), [Change::Selection, Change::Edited]);
    assert!(cx.read(|cx| a.can_undo(cx)));
    cx.update(|cx| a.run(Command::Undo, cx));
    assert_eq!(md(&a, cx), "hello\n");
    assert!(cx.read(|cx| a.can_redo(cx)));
    cx.update(|cx| a.run(Command::Redo, cx));
    assert_eq!(md(&a, cx), "**hello**\n");

    // A caret at the end; typing and splitting go through commands too.
    let doc = cx.read(|cx| a.document(cx));
    let id = doc.flat()[0];
    cx.update(|cx| {
        a.select(Selection::caret(id, 5), cx);
        a.run(Command::Newline, cx);
        a.run(Command::InsertText("world".into()), cx);
    });
    assert_eq!(md(&a, cx), "**hello**\n\nworld\n");
    assert!(matches!(cx.read(|cx| a.selection(cx)), Selection::Text { .. }));
    cx.update(|cx| a.run(Command::Backspace, cx));
    assert_eq!(md(&a, cx), "**hello**\n\nworl\n");
}

#[ui::test]
fn replace_text_keeps_the_caret_on_its_text(cx: &mut TestAppContext) {
    setup(cx);
    let a = cx.update(|cx| Editor::from_markdown("world\n", Options::new(1), cx));
    let id = cx.read(|cx| a.document(cx)).flat()[0];
    let (heard, _s) = listen(&a, cx);
    cx.update(|cx| {
        a.select(Selection::caret(id, 3), cx);
        assert!(a.run(Command::ReplaceText { block: id, range: 0..0, with: "hello ".into() }, cx));
    });
    assert_eq!(md(&a, cx), "hello world\n");
    assert_eq!(cx.read(|cx| a.selection(cx)), Selection::caret(id, 9), "still after \"wor\"");
    assert_eq!(heard.borrow().last(), Some(&Change::Edited));
    // A person typing at the caret goes on where they were.
    assert!(cx.update(|cx| a.run(Command::InsertText("-".into()), cx)));
    assert_eq!(md(&a, cx), "hello wor-ld\n");
    assert!(cx.update(|cx| a.run(Command::Undo, cx)));
    assert!(cx.update(|cx| a.run(Command::Undo, cx)));
    assert_eq!(md(&a, cx), "world\n", "the replacement was one undo step");
    assert!(!cx.update(|cx| a.run(Command::Undo, cx)), "nothing left to undo");
    assert!(!cx.update(|cx| a.run(Command::SelectAll, cx)), "the document is the same");

    // Ranges off the text or inside a character do nothing.
    let a = cx.update(|cx| Editor::from_markdown("é\n", Options::new(1), cx));
    let id = cx.read(|cx| a.document(cx)).flat()[0];
    let (heard, _s) = listen(&a, cx);
    cx.update(|cx| {
        // The last range ends before it starts.
        for range in [1..1, 0..9, std::ops::Range { start: 2, end: 1 }] {
            assert!(!a.run(Command::ReplaceText { block: id, range, with: "x".into() }, cx));
        }
        assert!(!a.run(Command::ReplaceText { block: id, range: 0..0, with: String::new() }, cx));
        // Over the text limit of a block, the store refuses it.
        let with = "x".repeat((1 << 20) + 1);
        assert!(!a.run(Command::ReplaceText { block: id, range: 0..0, with }, cx), "refused");
    });
    assert_eq!(md(&a, cx), "é\n");
    assert!(heard.borrow().is_empty());
    assert!(!cx.read(|cx| a.can_undo(cx)));

    // A read-only editor refuses it.
    cx.update(|cx| {
        a.set_read_only(true, cx);
        assert!(!a.run(Command::ReplaceText { block: id, range: 0..2, with: "e".into() }, cx));
    });
    assert_eq!(md(&a, cx), "é\n");
}

/// Two replicas, each forwarding what it edits to the other.
fn pair(cx: &mut TestAppContext) -> (Editor, Editor, Vec<Subscription>) {
    let a = cx.update(|cx| Editor::from_markdown("shared\n", Options::new(1), cx));
    let bytes = cx.read(|cx| a.save(cx)).expect("saves");
    let b = cx.update(|cx| Editor::open(&bytes, Options::new(2), cx)).expect("opens");
    let link = |from: &Editor, to: &Editor, cx: &mut App| {
        let to = to.clone();
        from.subscribe(cx, move |from, change, cx| {
            if *change == Change::Edited {
                let updates = from.updates_since(&to.version(cx), cx).expect("exports");
                to.apply_update(&updates, cx).expect("merges");
            }
        })
    };
    let subs = cx.update(|cx| vec![link(&a, &b, cx), link(&b, &a, cx)]);
    cx.run_until_parked();
    (a, b, subs)
}

#[ui::test]
fn two_editors_stay_in_step(cx: &mut TestAppContext) {
    setup(cx);
    let (a, b, _subs) = pair(cx);
    let (heard_b, _s) = listen(&b, cx);
    let id = cx.read(|cx| a.document(cx)).flat()[0];
    cx.update(|cx| {
        a.select(Selection::caret(id, 6), cx);
        a.run(Command::InsertText(" text".into()), cx);
    });
    cx.run_until_parked();
    assert_eq!(md(&b, cx), "shared text\n");
    assert!(heard_b.borrow().contains(&Change::Merged));
    assert!(!heard_b.borrow().contains(&Change::Edited), "a merge is not an edit");

    cx.update(|cx| {
        b.select(Selection::caret(id, 0), cx);
        b.run(Command::InsertText("All ".into()), cx);
    });
    cx.run_until_parked();
    assert_eq!(md(&a, cx), "All shared text\n");
    assert_eq!(md(&a, cx), md(&b, cx));

    // Undo is this replica's own: undoing in b takes back b's typing only.
    assert!(cx.read(|cx| b.can_undo(cx)));
    cx.update(|cx| b.run(Command::Undo, cx));
    cx.run_until_parked();
    assert_eq!(md(&a, cx), "shared text\n");
    assert_eq!(md(&b, cx), "shared text\n");
}

#[ui::test]
fn updates_merge_in_any_order(cx: &mut TestAppContext) {
    setup(cx);
    let a = cx.update(|cx| Editor::from_markdown("one\n", Options::new(1), cx));
    let bytes = cx.read(|cx| a.save(cx)).expect("saves");
    let b = cx.update(|cx| Editor::open(&bytes, Options::new(2), cx)).expect("opens");
    let start = cx.read(|cx| a.version(cx));
    let id = cx.read(|cx| a.document(cx)).flat()[0];
    // Both edit before either hears of the other.
    cx.update(|cx| {
        a.select(Selection::caret(id, 3), cx);
        a.run(Command::InsertText("!".into()), cx);
        b.select(Selection::caret(id, 0), cx);
        b.run(Command::InsertText("#".into()), cx);
    });
    let from_a = cx.read(|cx| a.updates_since(&start, cx)).expect("exports");
    let from_b = cx.read(|cx| b.updates_since(&start, cx)).expect("exports");
    cx.update(|cx| {
        b.apply_update(&from_a, cx).expect("merges");
        a.apply_update(&from_b, cx).expect("merges");
        // Twice changes nothing.
        a.apply_update(&from_b, cx).expect("merges");
    });
    assert_eq!(md(&a, cx), md(&b, cx));
    assert!(md(&a, cx).contains('!') && md(&a, cx).contains('#'));
}

#[ui::test]
fn read_only_refuses_edits_but_merges(cx: &mut TestAppContext) {
    setup(cx);
    let a = cx.update(|cx| Editor::from_markdown("text\n", Options::new(1), cx));
    let bytes = cx.read(|cx| a.save(cx)).expect("saves");
    let options = Options::new(2).mode(Mode::Compact).read_only(true);
    let b = cx.update(|cx| Editor::open(&bytes, options, cx)).expect("opens");
    assert!(cx.read(|cx| b.is_read_only(cx)));
    cx.update(|cx| {
        b.run(Command::SelectAll, cx);
        b.run(Command::InsertText("gone".into()), cx);
        b.run(Command::ToggleMark(Mark::Italic), cx);
    });
    assert_eq!(md(&b, cx), "text\n");
    assert!(!cx.read(|cx| b.can_undo(cx)));

    let version = cx.read(|cx| b.version(cx));
    cx.update(|cx| {
        a.run(Command::SelectAll, cx);
        a.run(Command::InsertText("new".into()), cx);
        let updates = a.updates_since(&version, cx).expect("exports");
        b.apply_update(&updates, cx).expect("merges while read-only");
    });
    assert_eq!(md(&b, cx), "new\n");

    // Leaving read-only gives back the mode it was made with.
    cx.update(|cx| b.set_read_only(false, cx));
    assert_eq!(cx.read(|cx| b.mode(cx)), Mode::Compact);
    cx.update(|cx| {
        b.run(Command::SelectAll, cx);
        b.run(Command::InsertText("edited".into()), cx);
    });
    assert_eq!(md(&b, cx), "edited\n");
    cx.update(|cx| b.set_mode(Mode::Document, cx));
    assert_eq!(cx.read(|cx| b.mode(cx)), Mode::Document);
}

#[ui::test]
fn load_replaces_the_document_and_keeps_subscribers(cx: &mut TestAppContext) {
    setup(cx);
    let a = cx.update(|cx| Editor::from_markdown("first\n", Options::new(1), cx));
    let saved = cx.read(|cx| a.save(cx)).expect("saves");
    cx.update(|cx| {
        a.run(Command::SelectAll, cx);
        a.run(Command::InsertText("second".into()), cx);
        a.set_read_only(true, cx);
    });
    let (heard, _s) = listen(&a, cx);
    cx.update(|cx| a.load(&saved, 7, cx)).expect("loads");
    cx.run_until_parked();
    assert_eq!(md(&a, cx), "first\n");
    assert!(cx.read(|cx| a.is_read_only(cx)), "read-only carries over");
    assert_eq!(*heard.borrow(), [Change::Loaded]);
    cx.update(|cx| {
        a.set_read_only(false, cx);
        a.run(Command::SelectAll, cx);
        a.run(Command::InsertText("third".into()), cx);
    });
    cx.run_until_parked();
    assert_eq!(md(&a, cx), "third\n");
    assert!(heard.borrow().contains(&Change::Edited), "still subscribed after a load");
}

#[ui::test]
fn compact_editors_submit(cx: &mut TestAppContext) {
    setup(cx);
    let a = cx.update(|cx| Editor::from_markdown("hi\n", Options::new(1).mode(Mode::Compact), cx));
    let (_host, vcx) = cx.add_window_view(|_, _| Host { editor: a.clone() });
    vcx.update(|window, cx| a.focus(window, cx));
    vcx.run_until_parked();
    let heard: Rc<RefCell<Vec<Change>>> = Rc::default();
    let log = heard.clone();
    let _s = vcx.update(|_, cx| a.subscribe(cx, move |_, c, _| log.borrow_mut().push(c.clone())));
    vcx.run_until_parked();
    vcx.update(|window, cx| window.draw(cx).clear(cx));
    vcx.simulate_keystrokes("enter");
    assert!(heard.borrow().contains(&Change::Submitted));
    assert_eq!(vcx.read(|cx| a.markdown(cx)), "hi\n");
}

struct Host {
    editor: Editor,
}

impl ui::Render for Host {
    fn render(&mut self, _: &mut ui::Window, cx: &mut ui::Context<Self>) -> impl ui::IntoElement {
        self.editor.element(cx)
    }
}

#[ui::test]
fn theme_hooks_switch_appearance(cx: &mut TestAppContext) {
    setup(cx);
    cx.update(|cx| theme::set_appearance(Appearance::Dark, cx));
    assert!(cx.read(theme::appearance).is_dark());
    let radius = cx.update(|cx| theme::update(cx, |theme| theme.radius));
    assert_eq!(cx.read(|cx| theme::current(cx).radius), radius);
    cx.update(|cx| theme::set_appearance(Appearance::Light, cx));
    assert!(!cx.read(theme::appearance).is_dark());
}

#[ui::test]
fn import_reads_another_apps_export_and_lists_what_it_does_not_have(cx: &mut TestAppContext) {
    use isonomic_editor::import::Format;
    setup(cx);
    let html = "<h1>Notes</h1><p>Some <b>bold</b><blink>!</blink></p><script>x()</script>";
    let (a, unknown) =
        cx.update(|cx| Editor::import(html, Format::Html, Options::new(1), cx)).expect("reads");
    assert_eq!(md(&a, cx), "# Notes\n\nSome **bold**!\n");
    let named: Vec<(&str, bool)> = unknown.iter().map(|u| (u.what.as_str(), u.kept)).collect();
    assert_eq!(named, [("<blink>", true), ("script", false)]);
    // Typing goes into the imported text, and nothing imported is undone.
    cx.update(|cx| a.run(Command::InsertText("Big ".into()), cx));
    assert_eq!(md(&a, cx), "# Big Notes\n\nSome **bold**!\n");
    assert!(cx.update(|cx| a.run(Command::Undo, cx)));
    assert_eq!(md(&a, cx), "# Notes\n\nSome **bold**!\n");
    assert!(!cx.read(|cx| a.can_undo(cx)), "the import is no undo step");

    // Canonical JSON takes fresh IDs; JSON that cannot be read is refused.
    let json = r#"{"format":"isonomic.doc/1","blocks":[{"id":"7","type":"paragraph"}]}"#;
    let (b, _) = cx.update(|cx| Editor::import(json, Format::Json, Options::new(2), cx)).unwrap();
    assert!(!cx.read(|cx| b.document(cx)).contains(isonomic_editor::model::BlockId(7)));
    let bad = cx.update(|cx| Editor::import("{", Format::Json, Options::new(3), cx));
    assert!(matches!(bad, Err(Error::Open(_))));
}
