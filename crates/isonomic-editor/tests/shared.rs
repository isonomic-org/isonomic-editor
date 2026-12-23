// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Synced blocks as an app has them (B53): made through the host, saved
//! and synced by ID, and opened again in another editor.

extern crate ui as gpui;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use isonomic_editor::extend::Extensions;
use isonomic_editor::host::{Host, HostFuture, NewShared, SharedDoc};
use isonomic_editor::model::{BlockId, Selection, kinds};
use isonomic_editor::{Change, Command, Editor, Error, Options};
use ui::{
    AnyView, App, Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div,
};
use ui::{TestAppContext, VisualTestContext};

/// An app that keeps shared documents in memory.
#[derive(Default)]
struct Kept {
    docs: RefCell<HashMap<String, Vec<u8>>>,
    replicas: Cell<u64>,
    refuses: Cell<bool>,
}

impl Kept {
    /// A number for a replica. The first is also the page's: the blocks
    /// that come from there must not meet IDs made here.
    fn replica(&self) -> u64 {
        self.replicas.set(self.replicas.get() + 1);
        self.replicas.get()
    }
}

struct AppHost(Rc<Kept>);

impl Host for AppHost {
    fn keeps_shared(&self) -> bool {
        true
    }

    fn shared_create(&self, _: &mut App) -> HostFuture<Option<NewShared>> {
        let id = format!("doc-{}", self.0.docs.borrow().len() + 1);
        let made = (!self.0.refuses.get()).then(|| NewShared::new(id, self.0.replica()));
        Box::pin(async move { made })
    }

    fn shared_open(&self, id: &str, _: &mut App) -> HostFuture<Option<SharedDoc>> {
        let bytes = self.0.docs.borrow().get(id).cloned();
        let given = bytes.map(|bytes| SharedDoc::new(self.0.replica(), bytes));
        Box::pin(async move { given })
    }
}

struct Shell(AnyView);

impl Render for Shell {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.0.clone())
    }
}

fn settle(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    cx.run_until_parked();
}

/// An editor of `kept`'s app in a window, that saves shared documents as
/// they change, as an app does.
fn open<'a>(
    kept: &Rc<Kept>,
    make: impl FnOnce(Options, &mut App) -> Editor,
    replica: u64,
    cx: &'a mut TestAppContext,
) -> (Editor, &'a mut VisualTestContext) {
    let extensions = Extensions::new().host(AppHost(kept.clone())).build().unwrap();
    let options = Options::new(replica).extensions(extensions);
    let editor = cx.update(|cx| make(options, cx));
    let saves = kept.clone();
    cx.update(|cx| {
        editor
            .subscribe(cx, move |editor, change, cx| {
                if let Change::SharedEdited(id) = change {
                    let bytes = editor.shared_save(id, cx).unwrap();
                    saves.docs.borrow_mut().insert(id.clone(), bytes);
                }
            })
            .detach();
    });
    let element = cx.update(|cx| editor.element(cx));
    let (_, cx) = cx.add_window_view(|_, _| Shell(element));
    cx.update(|window, cx| editor.focus(window, cx));
    settle(cx);
    (editor, cx)
}

fn roots(editor: &Editor, cx: &mut VisualTestContext) -> Vec<BlockId> {
    cx.read(|cx| editor.document(cx).root().to_vec())
}

fn run(editor: &Editor, command: Command, cx: &mut VisualTestContext) -> bool {
    let done = cx.update(|_, cx| editor.run(command, cx));
    settle(cx);
    done
}

/// Moves the first two blocks of "one", "two" and "three" into "doc-1".
fn shared<'a>(
    kept: &Rc<Kept>,
    cx: &'a mut TestAppContext,
) -> (Editor, BlockId, &'a mut VisualTestContext) {
    cx.update(isonomic_editor::init);
    let make = |options, cx: &mut App| Editor::from_markdown("one\n\ntwo\n\nthree\n", options, cx);
    let (editor, cx) = open(kept, make, 1, cx);
    let two = roots(&editor, cx)[..2].to_vec();
    cx.update(|_, cx| editor.select(Selection::Blocks(two), cx));
    run(&editor, Command::TurnIntoSynced, cx);
    let id = roots(&editor, cx)[0];
    (editor, id, cx)
}

#[ui::test]
fn blocks_become_a_shared_document_the_app_saves(cx: &mut TestAppContext) {
    let kept = Rc::<Kept>::default();
    let (editor, id, cx) = shared(&kept, cx);
    let doc = cx.read(|cx| editor.document(cx));
    assert_eq!(doc.len(), 2);
    assert!(doc.get(id).unwrap().kind.is(kinds::SYNCED));
    assert_eq!(cx.read(|cx| editor.shared_documents(cx)), ["doc-1"]);
    assert!(kept.docs.borrow().contains_key("doc-1"), "the app was told to save it");
    assert_eq!(cx.read(|cx| editor.readable_markdown(cx)), "one\n\ntwo\n\nthree\n");

    // The caret goes in; commands on the selection follow it.
    cx.simulate_keystrokes("enter");
    settle(cx);
    assert_eq!(cx.read(|cx| editor.inside_synced(cx)), Some(id));
    assert!(run(&editor, Command::InsertText("zero ".into()), cx));
    assert!(run(&editor, Command::Newline, cx), "its new blocks have IDs of their own");
    assert_eq!(cx.read(|cx| editor.plain_text(cx)), "zero \none\ntwo\nthree\n");
    assert!(!run(&editor, Command::TurnIntoSynced, cx), "not inside another");
    assert_eq!(cx.read(|cx| editor.document(cx)).len(), 2, "the page did not change");

    // Undo goes back through both, to the page's own blocks.
    for _ in 0..3 {
        assert!(run(&editor, Command::Undo, cx));
    }
    assert!(!cx.read(|cx| editor.can_undo(cx)));
    assert!(!run(&editor, Command::Undo, cx));
    assert_eq!(cx.read(|cx| editor.markdown(cx)), "one\n\ntwo\n\nthree\n");
    for _ in 0..3 {
        assert!(run(&editor, Command::Redo, cx));
    }
    assert_eq!(cx.read(|cx| editor.plain_text(cx)), "zero \none\ntwo\nthree\n");
}

#[ui::test]
fn it_opens_in_another_editor_and_stays_in_step(cx: &mut TestAppContext) {
    let kept = Rc::<Kept>::default();
    let page = {
        let (editor, _, cx) = shared(&kept, cx);
        cx.simulate_keystrokes("enter");
        settle(cx);
        run(&editor, Command::InsertText("zero ".into()), cx);
        assert!(!cx.read(|cx| editor.json(cx)).contains("zero"), "the page's copy is as it was");
        assert!(cx.update(|_, cx| editor.refresh_fallbacks(cx)));
        assert!(!cx.update(|_, cx| editor.refresh_fallbacks(cx)), "nothing more to write");
        assert!(cx.read(|cx| editor.json(cx)).contains("zero"));
        assert!(cx.read(|cx| editor.can_undo(cx)));
        (editor.clone(), cx.read(|cx| editor.save(cx)).unwrap())
    };
    let (first, bytes) = page;
    let (second, cx) = open(&kept, |options, cx| Editor::open(&bytes, options, cx).unwrap(), 2, cx);
    assert_eq!(cx.read(|cx| second.shared_documents(cx)), ["doc-1"]);

    // An edit in one, carried to the other by the app.
    let version = cx.read(|cx| second.shared_version("doc-1", cx)).unwrap();
    cx.update(|_, cx| first.run(Command::InsertText("and ".into()), cx));
    let updates = cx.read(|cx| first.shared_updates_since("doc-1", &version, cx)).unwrap();
    cx.update(|_, cx| second.shared_apply_update("doc-1", &updates, cx)).unwrap();
    assert_eq!(cx.read(|cx| second.plain_text(cx)), "zero and one\ntwo\nthree\n");

    let damaged = cx.update(|_, cx| second.shared_apply_update("doc-1", &[7; 9], cx));
    assert!(matches!(damaged, Err(Error::Update(_))));
    assert_eq!(cx.read(|cx| second.shared_save("doc-9", cx)), Err(Error::NotOpen));
}

#[ui::test]
fn placing_it_again_and_taking_it_apart(cx: &mut TestAppContext) {
    let kept = Rc::<Kept>::default();
    let (editor, id, cx) = shared(&kept, cx);
    let last = *roots(&editor, cx).last().unwrap();
    cx.update(|_, cx| editor.select(Selection::Blocks(vec![last]), cx));
    assert!(run(&editor, Command::InsertSynced("doc-1".into()), cx));
    // The page ends with an empty paragraph, as after any such block.
    assert_eq!(cx.read(|cx| editor.plain_text(cx)), "one\ntwo\nthree\none\ntwo\n\n");
    assert!(run(&editor, Command::Unsync(id), cx));
    assert!(!run(&editor, Command::Unsync(id), cx));
    let doc = cx.read(|cx| editor.document(cx));
    let kinds: Vec<_> = doc.root().iter().map(|id| doc.get(*id).unwrap().kind.as_str()).collect();
    assert_eq!(kinds, ["paragraph", "paragraph", "paragraph", "synced", "paragraph"]);

    // Its own from here on.
    let text = "own ".to_owned();
    let into = Command::ReplaceText { block: doc.root()[0], range: 0..0, with: text };
    assert!(run(&editor, into, cx));
    assert_eq!(cx.read(|cx| editor.plain_text(cx)), "own one\ntwo\nthree\none\ntwo\n\n");
}

#[ui::test]
fn nothing_happens_without_an_app_that_keeps_them(cx: &mut TestAppContext) {
    let kept = Rc::<Kept>::default();
    kept.refuses.set(true);
    let (editor, _, cx) = shared(&kept, cx);
    assert_eq!(cx.read(|cx| editor.markdown(cx)), "one\n\ntwo\n\nthree\n");
    assert!(!cx.read(|cx| editor.can_undo(cx)));
    let hostless = cx.update(|_, cx| Editor::from_markdown("a\n", Options::new(3), cx));
    assert!(!run(&hostless, Command::TurnIntoSynced, cx));
    assert_eq!(cx.read(|cx| hostless.markdown(cx)), "a\n");
}
