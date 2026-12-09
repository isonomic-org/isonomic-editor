// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An app's view of a block type with text: the view places the
//! element of the block's text, and typing, an input method, marks,
//! undo and paste work in it as in any block. Enter follows the type's
//! declaration; an empty block shows the view's hint; a view that
//! panics leaves its text drawn and editable.

extern crate ui as gpui;

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use common::{keys, settle, type_text};
use editor_blocks::{BlockSpec, Specs};
use editor_gpui::extend::{BlockCx, BlockSelection, BlockView, BlockViews, Frame};
use editor_gpui::{EditorState, EditorView};
use editor_model::{
    BlockDraft, BlockId, BlockKind, BlockSchema, ChildPolicy, ContentKind, Enter, IdSource as _,
    InlineText, Intent, Op, Position, Selection, Transaction,
};
use ui::{
    AnyElement, App, AppContext as _, ClipboardItem, Entity, EntityInputHandler as _,
    Focusable as _, IntoElement as _, ParentElement as _, SharedString, Styled as _,
    TestAppContext, VisualTestContext, Window, div,
};

const NOTE: &str = "acme.note";
const STEP: &str = "acme.step";
const MEMO: &str = "acme.memo";

struct Type(&'static str, ContentKind, Option<Enter>);

impl BlockSpec for Type {
    fn name(&self) -> &'static str {
        self.0
    }

    fn schema(&self) -> BlockSchema {
        let schema = BlockSchema::new(self.0, self.1, ChildPolicy::Any);
        match self.2 {
            Some(enter) => schema.enter(enter),
            None => schema,
        }
    }
}

/// What the views saw, for the tests to read.
#[derive(Default)]
struct Seen {
    selection: RefCell<Option<BlockSelection>>,
    panic: Cell<bool>,
    frames: Cell<u32>,
    /// The color its frame names; none draws no frame.
    frame: RefCell<Option<&'static str>>,
    hint: RefCell<&'static str>,
}

/// Draws a mark before the block's text; `place` says whether it puts
/// the text in what it returns.
struct TextView {
    place: bool,
    seen: Rc<Seen>,
}

impl BlockView for TextView {
    fn render(&self, block: &BlockCx<'_>, _: &mut Window, _: &mut App) -> AnyElement {
        if self.seen.panic.get() {
            panic!("the view fails on purpose");
        }
        self.seen.selection.replace(Some(block.selection().clone()));
        let row = div().flex().flex_row().gap_2().child("*");
        let row = match self.place.then(|| block.text()).flatten() {
            Some(text) => row.child(div().flex_1().min_w_0().child(text)),
            None => row,
        };
        assert!(!self.place || block.text().is_none(), "the text is given once");
        row.into_any_element()
    }

    fn hint(&self, _: &BlockCx<'_>) -> Option<SharedString> {
        Some(SharedString::new_static(*self.seen.hint.borrow()))
    }

    fn frame(&self, _: &BlockCx<'_>) -> Frame {
        self.seen.frames.set(self.seen.frames.get() + 1);
        match *self.seen.frame.borrow() {
            Some(name) => Frame::Bar(name.into()),
            None => Frame::None,
        }
    }
}

struct Fixture<'a> {
    view: Entity<EditorView>,
    cx: &'a mut VisualTestContext,
    seen: Rc<Seen>,
}

fn open(cx: &mut TestAppContext) -> Fixture<'_> {
    cx.update(|cx| {
        ui::init(cx);
        editor_gpui::init(cx);
    });
    let specs = Specs::with(vec![
        Box::new(Type(NOTE, ContentKind::Inline, None)),
        Box::new(Type(STEP, ContentKind::Inline, Some(Enter::SameKind))),
        Box::new(Type(MEMO, ContentKind::Plain, None)),
    ])
    .unwrap();
    let seen = Rc::<Seen>::default();
    seen.hint.replace("Write a note");
    seen.frame.replace(Some("blue"));
    let view_of = |place| Rc::new(TextView { place, seen: seen.clone() }) as Rc<dyn BlockView>;
    let views = BlockViews::new(
        vec![
            (BlockKind::new(NOTE), view_of(true)),
            (BlockKind::new(STEP), view_of(true)),
            (BlockKind::new(MEMO), view_of(false)),
        ],
        Rc::new(editor_gpui::extend::ManualClock::new()),
        false,
    );
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| EditorState::from_markdown_with(specs, "before\n", 1, cx));
        let mut view = EditorView::new(state, cx);
        view.set_views(views, cx);
        let focus = view.focus_handle(cx);
        window.focus(&focus, cx);
        view
    });
    settle(vcx);
    Fixture { view, cx: vcx, seen }
}

impl Fixture<'_> {
    /// Adds a block of `kind` holding `text` at the end of the document
    /// (under `parent` when given) and puts the caret at its end.
    fn add(&mut self, kind: &str, text: &str, parent: Option<BlockId>) -> BlockId {
        let state = self.view.read_with(self.cx, |view, _| view.state().clone());
        let id = state.update(self.cx, |state, cx| {
            let id = state.store_mut().ids().next_id();
            let index = state.snapshot().children(parent).len();
            let block = BlockDraft::new(id, kind).text(InlineText::plain(text));
            let tx = Transaction::new(Intent::Command).op(Op::InsertBlock { parent, index, block });
            assert!(state.apply(tx, cx));
            state.select(Selection::caret(id, text.len()), cx);
            id
        });
        settle(self.cx);
        id
    }

    fn select(&mut self, selection: Selection) {
        self.view.update(self.cx, |view, cx| {
            view.state().update(cx, |state, cx| state.select(selection, cx))
        });
        settle(self.cx);
    }

    fn text(&mut self, id: BlockId) -> String {
        self.view.read_with(self.cx, |view, cx| {
            let doc = view.state().read(cx).snapshot();
            doc.get(id).map(|block| block.content.text().to_owned()).unwrap_or_default()
        })
    }

    fn markdown(&mut self) -> String {
        self.view.read_with(self.cx, |view, cx| view.state().read(cx).markdown())
    }

    fn order(&mut self) -> Vec<(BlockId, String)> {
        self.view.read_with(self.cx, |view, cx| {
            let doc = view.state().read(cx).snapshot();
            let ids = doc.flat();
            ids.iter().map(|id| (*id, doc.get(*id).unwrap().kind.as_str().to_owned())).collect()
        })
    }

    fn drawn_by_view(&mut self, id: BlockId) -> bool {
        self.view.read_with(self.cx, |view, _| view.drawn_by_view(id))
    }

    /// Draws exactly one more frame.
    fn frame(&mut self) {
        self.view.update(self.cx, |_, cx| cx.notify());
        self.cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    fn marks(&mut self, id: BlockId) -> usize {
        self.view.read_with(self.cx, |view, _| view.frame_marks(id))
    }

    fn caret(&mut self, at: Position) -> Option<ui::Point<ui::Pixels>> {
        self.view.read_with(self.cx, |view, _| view.caret_point(at))
    }
}

#[ui::test]
fn typing_marks_undo_and_paste_work_in_a_custom_text_block(cx: &mut TestAppContext) {
    let mut f = open(cx);
    let note = f.add(NOTE, "", None);
    assert!(f.drawn_by_view(note), "the view draws the block");
    assert!(f.caret(Position::new(note, 0)).is_some(), "its text has a caret");
    type_text(f.cx, "hello");
    assert_eq!(f.text(note), "hello");
    assert_eq!(*f.seen.selection.borrow(), Some(BlockSelection::Text(5..5)));

    // A selection inside the text, made bold by the key, and undone.
    f.select(Selection::range(note, 0, 5));
    assert_eq!(*f.seen.selection.borrow(), Some(BlockSelection::Text(0..5)));
    keys(f.cx, "secondary-b");
    // Written as the type's fence, its text's marks in it.
    assert!(f.markdown().contains(r#""type":"bold""#), "{}", f.markdown());
    keys(f.cx, "secondary-z");
    assert!(!f.markdown().contains("bold"));

    // An input method composes and commits.
    f.select(Selection::caret(note, 5));
    f.view.update_in(f.cx, |view, window, cx| {
        view.replace_and_mark_text_in_range(None, "ni", None, window, cx);
        view.replace_text_in_range(None, "\u{4f60}", window, cx);
    });
    settle(f.cx);
    assert_eq!(f.text(note), "hello\u{4f60}");

    // A paste lands in the text.
    f.cx.write_to_clipboard(ClipboardItem::new_string("there".to_owned()));
    keys(f.cx, "secondary-v");
    assert_eq!(f.text(note), "hello\u{4f60}there");
    keys(f.cx, "secondary-z");
    assert_eq!(f.text(note), "hello\u{4f60}");
}

#[ui::test]
fn text_the_view_does_not_place_is_drawn_under_it(cx: &mut TestAppContext) {
    let mut f = open(cx);
    let memo = f.add(MEMO, "one", None);
    assert!(f.drawn_by_view(memo));
    assert!(f.caret(Position::new(memo, 3)).is_some(), "the text is drawn anyway");
    // Plain text: Enter is a line break, whatever else is declared.
    keys(f.cx, "enter");
    type_text(f.cx, "two");
    assert_eq!(f.text(memo), "one\ntwo");
}

#[ui::test]
fn enter_follows_the_type(cx: &mut TestAppContext) {
    let mut f = open(cx);
    let step = f.add(STEP, "ab", None);
    f.select(Selection::caret(step, 1));
    keys(f.cx, "enter");
    let kinds: Vec<String> = f.order().into_iter().map(|(_, kind)| kind).collect();
    assert_eq!(kinds, ["paragraph", STEP, STEP], "the same type continues");

    let note = f.add(NOTE, "cd", None);
    f.select(Selection::caret(note, 1));
    keys(f.cx, "enter");
    let order = f.order();
    assert_eq!(order.last().unwrap().1, "paragraph", "a paragraph follows by default");
    assert_eq!(f.text(order.last().unwrap().0), "d");

    // An empty one becomes a paragraph.
    let empty = f.add(NOTE, "", None);
    keys(f.cx, "enter");
    let kind = f.order().into_iter().find(|(id, _)| *id == empty).map(|(_, kind)| kind);
    assert_eq!(kind.as_deref(), Some("paragraph"));
}

#[ui::test]
fn an_empty_block_shows_the_views_hint(cx: &mut TestAppContext) {
    let mut f = open(cx);
    let note = f.add(NOTE, "", None);
    let width = |f: &mut Fixture<'_>| {
        let start = f.caret(Position::new(note, 0)).unwrap();
        f.caret(Position::new(note, 999)).unwrap().x - start.x
    };
    let long = width(&mut f);
    f.seen.hint.replace("W");
    f.frame();
    settle(f.cx);
    let short = width(&mut f);
    assert!(short > ui::px(1.), "a hint is drawn");
    assert!(long > short * 4., "the view's own words: {long:?} against {short:?}");
    assert!(!f.markdown().contains("Write a note"), "and is not part of the document");
}

#[ui::test]
fn a_frame_marks_the_block_and_its_children(cx: &mut TestAppContext) {
    let mut f = open(cx);
    let note = f.add(NOTE, "outer", None);
    f.seen.frames.set(0);
    f.frame();
    let alone = f.seen.frames.get();
    let child = f.add("paragraph", "inner", Some(note));
    let after = f.add("paragraph", "after", None);
    f.seen.frames.set(0);
    f.frame();
    assert_eq!(f.seen.frames.get(), alone, "asked as often however many rows are under it");
    assert_eq!((f.marks(note), f.marks(child), f.marks(after)), (1, 1, 0));
    // A color the editor does not know draws nothing; nor does none.
    f.seen.frame.replace(Some("nope"));
    f.frame();
    assert_eq!((f.marks(note), f.marks(child)), (0, 0));
    f.seen.frame.replace(None);
    f.frame();
    assert_eq!((f.marks(note), f.marks(child)), (0, 0));
}

#[ui::test]
fn a_press_in_its_text_places_the_caret(cx: &mut TestAppContext) {
    let mut f = open(cx);
    let note = f.add(NOTE, "alpha beta", None);
    f.select(Selection::caret(note, 0));
    let at = f.caret(Position::new(note, 6)).unwrap();
    f.cx.simulate_click(at + ui::point(ui::px(0.5), ui::px(6.)), ui::Modifiers::none());
    settle(f.cx);
    let selection = f.view.read_with(f.cx, |view, cx| view.state().read(cx).selection().clone());
    assert_eq!(selection, Selection::caret(note, 6));
}

#[ui::test]
fn a_view_that_panics_leaves_its_text_editable(cx: &mut TestAppContext) {
    let mut f = open(cx);
    let note = f.add(NOTE, "kept", None);
    assert!(f.drawn_by_view(note), "drawn by its view first");
    f.seen.panic.set(true);
    f.view.update(f.cx, |_, cx| cx.notify());
    settle(f.cx);
    assert!(!f.drawn_by_view(note));
    assert!(f.caret(Position::new(note, 0)).is_some(), "its text is drawn alone");
    f.select(Selection::caret(note, 4));
    type_text(f.cx, "!");
    assert_eq!(f.text(note), "kept!");
    assert_eq!(f.markdown().matches("kept!").count(), 1, "typed into one place");
}
