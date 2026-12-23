// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Embed blocks in a headless window (B50): drawn by the view of their
//! engine, which takes the keyboard and gives it back; the card where
//! nothing draws them; and the host asked what a new one is to show.

extern crate ui as gpui;

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use common::{blocks, keys, markdown, selection, settle, type_text};
use editor_blocks::Specs;
use editor_gpui::extend::{
    BlockViews, EmbedCx, EmbedHandle, EmbedView, ManualClock, embed_entry, embed_view,
};
use editor_gpui::host::{Host, HostFuture, Hosted};
use editor_gpui::{EditorState, EditorView, Preset};
use editor_model::{BlockId, Embed, Selection, kinds};
use ui::{
    AnyElement, App, AppContext as _, Entity, FocusHandle, Focusable as _, InteractiveElement as _,
    IntoElement as _, KeyDownEvent, Modifiers, ParentElement as _, Styled as _, TestAppContext,
    VisualTestContext, Window, div, point, px,
};

/// What the board's view saw, for the test to read.
#[derive(Default)]
struct Seen {
    renders: Cell<u32>,
    panics: Cell<bool>,
    embed: RefCell<Option<Embed>>,
    handle: RefCell<Option<EmbedHandle>>,
    focus: RefCell<Option<FocusHandle>>,
    keys: RefCell<Vec<String>>,
}

struct Board(Rc<Seen>);

#[derive(Default)]
struct Inside(Option<FocusHandle>);

impl EmbedView for Board {
    fn render(&self, embed: &EmbedCx<'_>, window: &mut Window, cx: &mut App) -> AnyElement {
        assert!(!self.0.panics.get(), "the board's view fails on purpose");
        self.0.renders.set(self.0.renders.get() + 1);
        self.0.embed.replace(Some(embed.embed().clone()));
        self.0.handle.replace(Some(embed.handle()));
        let seen = self.0.clone();
        let focus = self.focus(embed, window, cx).unwrap();
        div()
            .track_focus(&focus)
            .h(px(80.0))
            .child(embed.reference().to_owned())
            .on_key_down(move |event: &KeyDownEvent, _, _| {
                seen.keys.borrow_mut().push(event.keystroke.key.clone());
            })
            .into_any_element()
    }

    fn focus(&self, embed: &EmbedCx<'_>, _: &mut Window, cx: &mut App) -> Option<FocusHandle> {
        let kept = embed.state::<Inside>(cx);
        let focus =
            kept.update(cx, |kept, cx| kept.0.get_or_insert_with(|| cx.focus_handle()).clone());
        self.0.focus.replace(Some(focus.clone()));
        Some(focus)
    }
}

/// A host that answers with `gives` and writes down what it is asked.
#[derive(Default)]
struct Asked {
    gives: RefCell<Option<Embed>>,
    picks: RefCell<Vec<String>>,
    opened: RefCell<Vec<String>>,
}

struct Fake(Rc<Asked>);

impl Host for Fake {
    fn pick_embed(&self, engine: &str, _: &mut App) -> HostFuture<Option<Embed>> {
        self.0.picks.borrow_mut().push(engine.to_owned());
        let gives = self.0.gives.borrow().clone();
        Box::pin(async move { gives })
    }

    fn open_embed(&self, embed: &Embed, _: &mut App) -> bool {
        self.0.opened.borrow_mut().push(embed.reference.clone());
        true
    }
}

type Open<'a> = (Entity<EditorView>, Rc<Seen>, &'a mut VisualTestContext);

/// An editor of `text` that draws embeds of the engine `board`.
fn open<'a>(cx: &'a mut TestAppContext, text: &'static str) -> Open<'a> {
    cx.update(|cx| {
        ui::init(cx);
        editor_gpui::init(cx);
    });
    let seen = Rc::<Seen>::default();
    let views = vec![embed_view("board", Rc::new(Board(seen.clone())))];
    let views = BlockViews::new(views, Rc::new(ManualClock::new()), false);
    let specs = Specs::standard().with_rows(vec![embed_entry("board", "Board")]);
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| EditorState::from_markdown_with(specs, text, 1, cx));
        let mut view = EditorView::new(state, cx);
        view.set_views(views, cx);
        window.focus(&view.focus_handle(cx), cx);
        view
    });
    settle(vcx);
    (view, seen, vcx)
}

fn hosted(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Rc<Asked> {
    let asked = Rc::<Asked>::default();
    let host = Hosted::new(Fake(asked.clone()));
    view.update(cx, |view, cx| view.set_host(Some(host), cx));
    settle(cx);
    asked
}

/// Puts `embed` in at the selection, and selects its block.
fn put(view: &Entity<EditorView>, embed: &Embed, cx: &mut VisualTestContext) -> BlockId {
    let state = view.read_with(cx, |view, _| view.state().clone());
    assert!(state.update(cx, |state, cx| state.insert_embed(embed, cx)));
    settle(cx);
    let doc = state.read_with(cx, |state, _| state.snapshot());
    let made = |id: &BlockId| Embed::of(doc.block_ref(*id).unwrap()).as_ref() == Some(embed);
    let id = doc.flat().into_iter().find(made).unwrap();
    state.update(cx, |state, cx| state.select(Selection::Blocks(vec![id]), cx));
    settle(cx);
    id
}

fn embed(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) -> Embed {
    let doc = view.read_with(cx, |view, cx| view.state().read(cx).snapshot());
    Embed::of(doc.block_ref(id).unwrap()).unwrap()
}

fn inside(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| view.read(cx).embed_has_focus(id, window, cx))
}

fn drawn(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |view, _| view.drawn_by_view(id))
}

#[ui::test]
fn an_engine_draws_its_own_embeds_only(cx: &mut TestAppContext) {
    let (view, seen, cx) = open(cx, "before\n");
    let board = put(&view, &Embed::new("board", "b-1").title("Plan"), cx);
    assert!(drawn(&view, board, cx));
    assert_eq!(seen.embed.borrow().as_ref().unwrap().reference, "b-1");
    let renders = seen.renders.get();
    let grid = put(&view, &Embed::new("grid", "g-1"), cx);
    assert!(!drawn(&view, grid, cx), "no view for that engine");
    assert!(seen.renders.get() > renders);
    assert_eq!(seen.embed.borrow().as_ref().unwrap().engine, "board");
}

#[ui::test]
fn enter_goes_in_and_escape_comes_back(cx: &mut TestAppContext) {
    let (view, seen, cx) = open(cx, "before\n");
    let id = put(&view, &Embed::new("board", "b-1"), cx);
    let before = markdown(&view, cx);
    keys(cx, "enter");
    assert!(inside(&view, id, cx));
    // What the engine does not take must not reach the document.
    keys(cx, "backspace delete x secondary-z secondary-a enter tab");
    assert_eq!(markdown(&view, cx), before);
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![id]));
    for key in ["backspace", "delete", "x", "z", "enter"] {
        assert!(seen.keys.borrow().contains(&key.to_owned()), "{key} reaches the engine");
    }
    // Nor an action sent without a key.
    cx.dispatch_action(editor_gpui::Backspace);
    settle(cx);
    assert_eq!(markdown(&view, cx), before);
    assert!(inside(&view, id, cx));

    keys(cx, "escape");
    assert!(!inside(&view, id, cx));
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![id]));
    // The editor has the keyboard again.
    keys(cx, "backspace");
    assert!(!blocks(&view, cx).contains(&id));
}

#[ui::test]
fn a_press_in_an_embed_selects_it_and_goes_in(cx: &mut TestAppContext) {
    let (view, _, cx) = open(cx, "before\n\nafter\n");
    let id = put(&view, &Embed::new("board", "b-1"), cx);
    keys(cx, "up");
    assert_ne!(selection(&view, cx), Selection::Blocks(vec![id]));
    let bounds = view.read_with(cx, |view, _| view.row_bounds(id)).unwrap();
    cx.simulate_click(bounds.origin + point(px(60.0), px(20.0)), Modifiers::none());
    settle(cx);
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![id]));
    assert!(inside(&view, id, cx));
}

#[ui::test]
fn the_height_a_block_sets_is_its_rows(cx: &mut TestAppContext) {
    let (view, seen, cx) = open(cx, "before\n");
    let id = put(&view, &Embed::new("board", "b-1"), cx);
    let height = |cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| view.row_bounds(id)).unwrap().size.height
    };
    let own = height(cx);
    let handle = seen.handle.borrow().clone().unwrap();
    assert!(cx.update(|_, cx| handle.set_rows(cx, 20)));
    settle(cx);
    assert!(height(cx) > own);
    keys(cx, "secondary-z");
    assert_eq!(embed(&view, id, cx).rows, 0, "one undo step");
    settle(cx);
    assert_eq!(height(cx), own);
}

#[ui::test]
fn what_stands_for_an_embed_is_kept_with_no_undo_step(cx: &mut TestAppContext) {
    let (view, seen, cx) = open(cx, "");
    type_text(cx, "word");
    let id = put(&view, &Embed::new("board", "b-1").title("Old"), cx);
    let handle = seen.handle.borrow().clone().unwrap();
    assert!(cx.update(|_, cx| handle.describe(cx, "New", "one\ntwo")));
    settle(cx);
    let now = embed(&view, id, cx);
    assert_eq!((now.title.as_str(), now.fallback.as_str()), ("New", "one\ntwo"));
    assert!(!cx.update(|_, cx| handle.describe(cx, "New", "one\ntwo")), "nothing to write");
    keys(cx, "secondary-z");
    assert!(!blocks(&view, cx).contains(&id), "undo takes the insert, not the description");
}

#[ui::test]
fn a_view_that_panics_falls_back_to_the_card(cx: &mut TestAppContext) {
    let (view, seen, cx) = open(cx, "before\n");
    let asked = hosted(&view, cx);
    seen.panics.set(true);
    let id = put(&view, &Embed::new("board", "b-1").title("Plan").fallback("one"), cx);
    assert!(!drawn(&view, id, cx));
    // Enter opens it in the app instead.
    keys(cx, "enter");
    assert_eq!(*asked.opened.borrow(), ["b-1"]);
    assert!(!inside(&view, id, cx));
}

#[ui::test]
fn the_menu_row_asks_the_host_what_to_show(cx: &mut TestAppContext) {
    let (view, _, cx) = open(cx, "");
    type_text(cx, "/board");
    let rows = |cx: &mut VisualTestContext| {
        view.read_with(cx, |view, cx| view.state().read(cx).insert_menu().map(|m| m.entries.len()))
    };
    assert_eq!(rows(cx).unwrap_or(0), 0, "nothing to choose from without a host");
    keys(cx, "escape secondary-a backspace");

    let asked = hosted(&view, cx);
    // The answer's engine is not the block's: the block keeps its own.
    asked.gives.replace(Some(Embed::new("other", "b-7").title("Plan")));
    type_text(cx, "/board");
    assert_eq!(rows(cx), Some(1));
    keys(cx, "enter");
    assert_eq!(*asked.picks.borrow(), ["board"]);
    let id = blocks(&view, cx)
        .into_iter()
        .find(|id| {
            view.read_with(cx, |view, cx| {
                view.state().read(cx).snapshot().get(*id).unwrap().kind.is(kinds::EMBED)
            })
        })
        .expect("an embed was made");
    assert_eq!(embed(&view, id, cx), Embed::new("board", "b-7").title("Plan"));
    assert!(drawn(&view, id, cx));
}

#[ui::test]
fn an_embed_with_nothing_chosen_can_be_asked_for_again(cx: &mut TestAppContext) {
    let (view, seen, cx) = open(cx, "before\n");
    let asked = hosted(&view, cx);
    let id = put(&view, &Embed::new("board", ""), cx);
    assert_eq!(seen.renders.get(), 0, "the view is not asked to draw nothing");
    keys(cx, "enter");
    assert_eq!(asked.picks.borrow().len(), 1);
    assert_eq!(embed(&view, id, cx).reference, "", "the person chose nothing");
    asked.gives.replace(Some(Embed::new("board", "b-2")));
    keys(cx, "enter");
    assert_eq!(embed(&view, id, cx).reference, "b-2");
    // Chosen, it is not asked for again.
    assert!(!view.update(cx, |view, cx| view.pick_embed(id, cx)));
}

#[ui::test]
fn a_read_only_editor_asks_for_nothing(cx: &mut TestAppContext) {
    let (view, seen, cx) = open(cx, "before\n");
    let asked = hosted(&view, cx);
    let empty = put(&view, &Embed::new("board", ""), cx);
    let board = put(&view, &Embed::new("board", "b-1"), cx);
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.set_preset(Preset::ReadOnly, cx)));
    settle(cx);
    assert!(!view.update(cx, |view, cx| view.pick_embed(empty, cx)));
    let handle = seen.handle.borrow().clone().unwrap();
    assert_eq!(handle.id(), board);
    assert!(!cx.update(|_, cx| handle.describe(cx, "New", "")));
    assert!(asked.picks.borrow().is_empty());
}
