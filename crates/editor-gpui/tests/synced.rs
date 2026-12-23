// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Synced blocks in a headless window (B53): one shared document in two
//! places, the caret in and out of it, one undo order, and what shows
//! while it is not open.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{blocks, keys, markdown, open, selection, settle, type_text};
use editor_commands as cmd;
use editor_gpui::host::{Host, HostFuture, Hosted, NewShared, SharedDoc};
use editor_gpui::{BlockAction, EditorEvent, EditorState, EditorView, SharedStatus};
use editor_model::{BlockId, Position, Selection, Synced, kinds};
use ui::{
    App, AppContext as _, Entity, Focusable as _, Modifiers, TestAppContext, VisualTestContext,
};

#[derive(Default)]
struct Log {
    asked: RefCell<Vec<String>>,
    gives: RefCell<Option<SharedDoc>>,
}

struct Fake(Rc<Log>);

impl Host for Fake {
    fn keeps_shared(&self) -> bool {
        true
    }

    fn shared_create(&self, _: &mut App) -> HostFuture<Option<NewShared>> {
        Box::pin(async { Some(NewShared::new("made", 5)) })
    }

    fn shared_open(&self, id: &str, _: &mut App) -> HostFuture<Option<SharedDoc>> {
        self.0.asked.borrow_mut().push(id.to_owned());
        let given = self.0.gives.borrow().clone();
        Box::pin(async move { given })
    }
}

/// A page of `above`, a synced block of "one" and "two", and `below`.
fn page<'a>(
    cx: &'a mut TestAppContext,
    above: &str,
    below: &str,
) -> (Entity<EditorView>, BlockId, Rc<Log>, &'a mut VisualTestContext) {
    let (view, cx) = open(cx, &format!("{above}\n\n{below}\n"));
    let log = Rc::<Log>::default();
    let shared = cx.new(|cx| EditorState::from_markdown("one\n\ntwo\n", 7, cx));
    let bytes = shared.read_with(cx, |shared, _| shared.save().unwrap());
    *log.gives.borrow_mut() = Some(SharedDoc::new(9, bytes));
    let host = Hosted::new(Fake(log.clone()));
    view.update(cx, |view, cx| view.set_host(Some(host), cx));
    let after = blocks(&view, cx)[0];
    let id = place(&view, after, cx);
    (view, id, log, cx)
}

/// Puts a synced block showing "doc-1" in after block `after`.
fn place(view: &Entity<EditorView>, after: BlockId, cx: &mut VisualTestContext) -> BlockId {
    let state = view.read_with(cx, |view, _| view.state().clone());
    state.update(cx, |state, cx| {
        let (doc, at) = (state.snapshot(), Selection::Blocks(vec![after]));
        let placed = Synced::new("doc-1", "");
        let tx = cmd::insert_synced(&doc, &at, &placed, state.store_mut().ids());
        assert!(state.apply(tx.unwrap(), cx));
    });
    settle(cx);
    settle(cx);
    let doc = state.read_with(cx, |state, _| state.snapshot());
    doc.next_in_order(after).unwrap()
}

fn inner(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) -> Entity<EditorView> {
    view.read_with(cx, |view, _| view.synced_view(id).cloned()).expect("it is open")
}

fn put_caret(view: &Entity<EditorView>, at: Position, cx: &mut VisualTestContext) {
    let state = view.read_with(cx, |view, _| view.state().clone());
    state.update(cx, |state, cx| state.select(Selection::Text { anchor: at, head: at }, cx));
    settle(cx);
}

fn inside(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Option<BlockId> {
    let noted = view.read_with(cx, |view, cx| view.state().read(cx).inside_synced());
    let focused = cx.update(|window, cx| {
        let view = view.read(cx);
        let page = view.focus_handle(cx).is_focused(window);
        (page, noted.map(|id| view.synced_has_focus(id, window, cx)))
    });
    assert_eq!(focused, (noted.is_none(), noted.map(|_| true)), "the keyboard is where it says");
    noted
}

#[ui::test]
fn two_places_show_one_document_and_one_undo_order(cx: &mut TestAppContext) {
    let (view, first, log, cx) = page(cx, "above", "below");
    let second = place(&view, first, cx);
    assert_eq!(*log.asked.borrow(), ["doc-1"], "asked for once");
    let edits = Rc::new(RefCell::new(Vec::new()));
    let state = view.read_with(cx, |view, _| view.state().clone());
    let heard = edits.clone();
    let _heard = cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &EditorEvent, _| {
            if matches!(event, EditorEvent::Edited | EditorEvent::SharedEdited(_)) {
                heard.borrow_mut().push(event.clone());
            }
        })
    });

    let (a, b) = (inner(&view, first, cx), inner(&view, second, cx));
    let one = blocks(&a, cx)[0];
    let at = a.read_with(cx, |a, _| a.leaf_bounds(one)).unwrap();
    cx.simulate_click(at.center(), Modifiers::none());
    settle(cx);
    assert_eq!(inside(&view, cx), Some(first));
    keys(cx, "end");
    type_text(cx, "!");
    assert_eq!(markdown(&a, cx), "one!\n\ntwo\n");
    assert_eq!(markdown(&b, cx), "one!\n\ntwo\n");
    assert_eq!(*edits.borrow(), [EditorEvent::SharedEdited("doc-1".into())]);

    // An edit of the page, then back through both in order.
    let above = blocks(&view, cx)[0];
    let at = view.read_with(cx, |view, _| view.leaf_bounds(above)).unwrap();
    cx.simulate_click(at.center(), Modifiers::none());
    settle(cx);
    assert_eq!(inside(&view, cx), None);
    keys(cx, "end");
    type_text(cx, "?");
    assert!(markdown(&view, cx).starts_with("above?"));
    keys(cx, "secondary-z");
    assert!(markdown(&view, cx).starts_with("above\n"));
    assert_eq!(markdown(&a, cx), "one!\n\ntwo\n");
    keys(cx, "secondary-z");
    assert_eq!(markdown(&b, cx), "one\n\ntwo\n");
    assert_eq!(inside(&view, cx), Some(first), "the caret goes to where it was undone");
    keys(cx, "secondary-shift-z");
    assert_eq!(markdown(&a, cx), "one!\n\ntwo\n");
}

#[ui::test]
fn the_arrows_go_in_and_out_at_the_edges(cx: &mut TestAppContext) {
    let (view, id, _, cx) = page(cx, "above", "below");
    let shared = inner(&view, id, cx);
    let (one, two) = (blocks(&shared, cx)[0], blocks(&shared, cx)[1]);
    let (above, below) = (blocks(&view, cx)[0], blocks(&view, cx)[2]);

    put_caret(&view, Position::new(above, 5), cx);
    keys(cx, "right");
    assert_eq!(inside(&view, cx), Some(id));
    assert_eq!(selection(&shared, cx), Selection::caret(one, 0));
    keys(cx, "left");
    assert_eq!(inside(&view, cx), None);
    assert_eq!(selection(&view, cx), Selection::caret(above, 5));

    keys(cx, "home down");
    assert_eq!(selection(&shared, cx), Selection::caret(one, 0));
    keys(cx, "down");
    assert_eq!(selection(&shared, cx), Selection::caret(two, 0));
    assert_eq!(inside(&view, cx), Some(id));
    keys(cx, "down");
    assert_eq!(inside(&view, cx), None);
    assert_eq!(selection(&view, cx), Selection::caret(below, 0));
    keys(cx, "up");
    assert_eq!(selection(&shared, cx), Selection::caret(two, 0));
    keys(cx, "end right");
    assert_eq!(selection(&view, cx), Selection::caret(below, 0));
    keys(cx, "left");
    assert_eq!(selection(&shared, cx), Selection::caret(two, 3));
}

#[ui::test]
fn a_selection_that_crosses_the_edge_takes_the_whole_block(cx: &mut TestAppContext) {
    let (view, id, _, cx) = page(cx, "above", "below");
    let shared = inner(&view, id, cx);
    let whole = Selection::Blocks(vec![id]);
    let above = blocks(&view, cx)[0];
    put_caret(&view, Position::new(above, 5), cx);
    keys(cx, "right shift-left");
    assert_eq!(inside(&view, cx), None);
    assert_eq!(selection(&view, cx), whole);

    // Enter goes in; Escape lifts to the block inside, then out.
    keys(cx, "enter");
    assert_eq!(inside(&view, cx), Some(id));
    keys(cx, "escape");
    assert_eq!(selection(&shared, cx), Selection::Blocks(vec![blocks(&shared, cx)[0]]));
    assert_eq!(inside(&view, cx), Some(id));
    keys(cx, "escape");
    assert_eq!((inside(&view, cx), selection(&view, cx)), (None, whole.clone()));

    // A drag out of it.
    let one = blocks(&shared, cx)[0];
    let from = shared.read_with(cx, |shared, _| shared.leaf_bounds(one)).unwrap();
    let to = view.read_with(cx, |view, _| view.leaf_bounds(above)).unwrap();
    cx.simulate_mouse_down(from.center(), ui::MouseButton::Left, Modifiers::none());
    settle(cx);
    assert_eq!(inside(&view, cx), Some(id));
    cx.simulate_mouse_move(to.center(), ui::MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(to.center(), ui::MouseButton::Left, Modifiers::none());
    settle(cx);
    assert_eq!((inside(&view, cx), selection(&view, cx)), (None, whole));

    // Deleting it leaves the shared document as it was.
    keys(cx, "backspace");
    assert!(!blocks(&view, cx).contains(&id));
    assert_eq!(markdown(&shared, cx), "one\n\ntwo\n");
}

#[ui::test]
fn a_shared_document_takes_no_synced_block(cx: &mut TestAppContext) {
    let (view, id, _, cx) = page(cx, "above", "below");
    let shared = inner(&view, id, cx);
    let all = blocks(&view, cx);
    let state = view.read_with(cx, |view, _| view.state().clone());
    state.update(cx, |state, cx| state.select(Selection::Blocks(all), cx));
    keys(cx, "secondary-c");
    let two = blocks(&shared, cx)[1];
    let at = shared.read_with(cx, |shared, _| shared.leaf_bounds(two)).unwrap();
    cx.simulate_click(at.center(), Modifiers::none());
    keys(cx, "end secondary-v");
    let doc = shared.read_with(cx, |shared, cx| shared.state().read(cx).snapshot());
    assert!(doc.len() > 2, "the text came in");
    assert!(doc.flat().iter().all(|id| !doc.get(*id).unwrap().kind.is(kinds::SYNCED)));
}

#[ui::test]
fn one_that_is_missing_says_so_and_can_be_asked_for_again(cx: &mut TestAppContext) {
    let (view, id, log, cx) = page(cx, "above", "below");
    let state = view.read_with(cx, |view, _| view.state().clone());
    let status =
        |cx: &mut VisualTestContext| state.read_with(cx, |state, _| state.shared_status("doc-2"));
    let given = log.gives.take();
    *log.gives.borrow_mut() = Some(SharedDoc::new(9, vec![1, 2, 3]));
    // Damaged bytes are as good as none.
    state.update(cx, |state, cx| {
        let (doc, at) = (state.snapshot(), Selection::Blocks(vec![id]));
        let placed = Synced::new("doc-2", "");
        let tx = cmd::insert_synced(&doc, &at, &placed, state.store_mut().ids());
        assert!(state.apply(tx.unwrap(), cx));
    });
    settle(cx);
    assert_eq!(status(cx), SharedStatus::Missing);
    let other = blocks(&view, cx)[2];
    keys(cx, "enter");
    assert_eq!(inside(&view, cx), None, "there is nothing to go into");

    *log.gives.borrow_mut() = given;
    let row: &'static str = format!("synced-block-{other}").leak();
    let bounds = cx.debug_bounds(row).unwrap();
    // The control is at the end of the row's first line.
    let at = bounds.top_right() + ui::point(ui::px(-24.), ui::px(16.));
    cx.simulate_click(at, Modifiers::none());
    settle(cx);
    settle(cx);
    assert_eq!(status(cx), SharedStatus::Open);
    assert_eq!(*log.asked.borrow(), ["doc-1", "doc-2", "doc-2"]);
}

#[ui::test]
fn a_caret_far_down_in_one_is_brought_into_view(cx: &mut TestAppContext) {
    let (view, id, _, cx) = page(cx, "above", "below");
    let shared = inner(&view, id, cx);
    let two = blocks(&shared, cx)[1];
    let at = shared.read_with(cx, |shared, _| shared.leaf_bounds(two)).unwrap();
    cx.simulate_click(at.center(), Modifiers::none());
    keys(cx, "end");
    for _ in 0..80 {
        cx.simulate_keystrokes("enter");
    }
    settle(cx);
    settle(cx);
    let caret = shared.read_with(cx, |shared, cx| shared.head_point(cx)).unwrap();
    let height = cx.update(|window, _| window.viewport_size().height);
    assert!(caret.y > ui::px(0.) && caret.y < height, "{caret:?} in {height:?}");
}

fn open_menu(view: &Entity<EditorView>, block: BlockId, cx: &mut VisualTestContext) -> Vec<String> {
    let state = view.read_with(cx, |view, _| view.state().clone());
    state.update(cx, |state, cx| state.open_block_menu(block, Default::default(), cx));
    settle(cx);
    let rows = state.read_with(cx, |state, _| state.open_block_menu_rows());
    rows.into_iter().map(|(title, _)| title.to_string()).collect()
}

#[ui::test]
fn the_block_menu_makes_copies_and_takes_one_apart(cx: &mut TestAppContext) {
    let (view, id, log, cx) = page(cx, "above", "below");
    let above = blocks(&view, cx)[0];
    let has = |rows: &[String], title: &str| rows.iter().any(|row| row == title);
    let rows = open_menu(&view, above, cx);
    assert!(has(&rows, "Turn into synced block") && !has(&rows, "Unsync"));
    let press = |action, cx: &mut VisualTestContext| {
        view.update(cx, |view, cx| view.press_block_action(action, cx));
        settle(cx);
        settle(cx);
    };
    press(BlockAction::Share, cx);
    let made = blocks(&view, cx)[0];
    assert_ne!(made, above);
    assert_eq!(markdown(&inner(&view, made, cx), cx), "above\n");
    assert_eq!(*log.asked.borrow(), ["doc-1"], "one made here is not asked for");

    // A copy shows what the document says now, and pastes as another
    // block of it.
    let shared = inner(&view, id, cx);
    let state = shared.read_with(cx, |shared, _| shared.state().clone());
    state.update(cx, |state, cx| state.insert_text("new ", cx));
    let rows = open_menu(&view, id, cx);
    assert!(has(&rows, "Unsync") && !has(&rows, "Turn into synced block"));
    press(BlockAction::CopySynced, cx);
    let copied = cx.read_from_clipboard().and_then(|item| item.text()).unwrap();
    assert_eq!(copied, "new one\n\ntwo\n");
    keys(cx, "secondary-v");
    let doc = view.read_with(cx, |view, cx| view.state().read(cx).snapshot());
    let shows = |id: &&BlockId| {
        Synced::of(doc.block_ref(**id).unwrap()).is_some_and(|synced| synced.shared == "doc-1")
    };
    let places: Vec<BlockId> = doc.root().iter().filter(shows).copied().collect();
    let last = *places.last().unwrap();
    open_menu(&view, last, cx);
    press(BlockAction::Unsync, cx);
    let doc = view.read_with(cx, |view, cx| view.state().read(cx).snapshot());
    assert!(!doc.contains(last));
    assert!(markdown(&view, cx).contains("new one\n\ntwo\n"));

    // Inside a shared document there is no such row.
    let inside = blocks(&inner(&view, made, cx), cx)[0];
    let rows = open_menu(&inner(&view, made, cx), inside, cx);
    assert!(!rows.is_empty() && !has(&rows, "Turn into synced block"));
}

#[ui::test]
fn left_goes_on_into_it_from_text_read_right_to_left(cx: &mut TestAppContext) {
    let (view, id, _log, cx) = page(cx, "שלום", "עולם");
    let above = blocks(&view, cx)[0];
    put_caret(&view, Position::new(above, "שלום".len()), cx);
    keys(cx, "left");
    assert_eq!(inside(&view, cx), Some(id));
}

#[ui::test]
fn right_goes_back_into_it_from_text_read_right_to_left(cx: &mut TestAppContext) {
    let (view, id, _log, cx) = page(cx, "שלום", "עולם");
    let below = *blocks(&view, cx).last().unwrap();
    put_caret(&view, Position::new(below, 0), cx);
    // Over the empty paragraph after it, which reads as the text before.
    keys(cx, "right right");
    assert_eq!(inside(&view, cx), Some(id));
}
