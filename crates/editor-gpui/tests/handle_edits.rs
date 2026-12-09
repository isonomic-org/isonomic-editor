// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A block handle's grouped and settled edits (B26): a run of edits
//! with one key is one undo step until another local change comes
//! between; a settled edit is no undo step, goes with its block, and
//! reaches nothing outside it.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{keys, settle};
use editor_blocks::{BlockSpec, Specs};
use editor_gpui::extend::{
    BlockCx, BlockHandle, BlockView, BlockViews, CommandCx, Edit, ManualClock,
};
use editor_gpui::{EditorState, EditorView};
use editor_model::{
    BlockDraft, BlockId, BlockKind, BlockSchema, ChildPolicy, ContentKind, IdSource as _, Intent,
    Op, PropValue, Transaction,
};
use ui::{
    AnyElement, App, AppContext as _, Entity, Focusable as _, IntoElement as _, ParentElement as _,
    TestAppContext, VisualTestContext, Window, div,
};

const DIAL: &str = "acme.dial";

struct Dial;

impl BlockSpec for Dial {
    fn name(&self) -> &'static str {
        DIAL
    }

    fn schema(&self) -> BlockSchema {
        BlockSchema::new(DIAL, ContentKind::None, ChildPolicy::Any)
    }
}

/// Keeps the handle it was drawn with.
struct DialView(Rc<RefCell<Option<BlockHandle>>>);

impl BlockView for DialView {
    fn render(&self, block: &BlockCx<'_>, _: &mut Window, _: &mut App) -> AnyElement {
        self.0.replace(Some(block.handle()));
        div().child("dial").into_any_element()
    }
}

struct Fixture<'a> {
    view: Entity<EditorView>,
    cx: &'a mut VisualTestContext,
    dial: BlockId,
    handle: BlockHandle,
}

fn open(cx: &mut TestAppContext) -> Fixture<'_> {
    cx.update(|cx| {
        ui::init(cx);
        editor_gpui::init(cx);
    });
    let specs = Specs::with(vec![Box::new(Dial)]).unwrap();
    let kept = Rc::new(RefCell::new(None));
    let dial_view = DialView(kept.clone());
    let views = BlockViews::new(
        vec![(BlockKind::new(DIAL), Rc::new(dial_view))],
        Rc::new(ManualClock::new()),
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
    let state = view.read_with(vcx, |view, _| view.state().clone());
    let dial = state.update(vcx, |state, cx| {
        let id = state.store_mut().ids().next_id();
        let block = BlockDraft::new(id, DIAL);
        let tx =
            Transaction::new(Intent::Command).op(Op::InsertBlock { parent: None, index: 1, block });
        assert!(state.apply(tx, cx));
        id
    });
    settle(vcx);
    let handle = kept.borrow().clone().expect("drawn");
    Fixture { view, cx: vcx, dial, handle }
}

fn set(
    id: BlockId,
    key: &'static str,
    value: i64,
) -> impl FnOnce(&mut CommandCx<'_>) -> Option<Edit> {
    move |_| Some(Edit::new().set_prop(id, key, value))
}

impl Fixture<'_> {
    fn prop(&mut self, key: &str) -> Option<PropValue> {
        let id = self.dial;
        self.view.read_with(self.cx, |view, cx| {
            view.state().read(cx).snapshot().get(id).and_then(|b| b.props.get(key).cloned())
        })
    }

    fn grouped(&mut self, key: &str, value: i64) -> bool {
        let (handle, id) = (self.handle.clone(), self.dial);
        self.cx.update(|_, cx| handle.edit_grouped(cx, key, set(id, "at", value)))
    }

    fn edit(&mut self, value: i64) -> bool {
        let (handle, id) = (self.handle.clone(), self.dial);
        self.cx.update(|_, cx| handle.edit(cx, set(id, "at", value)))
    }

    fn settled(&mut self, key: &'static str, value: i64) -> bool {
        let (handle, id) = (self.handle.clone(), self.dial);
        self.cx.update(|_, cx| handle.settle(cx, set(id, key, value)))
    }

    fn undo(&mut self) -> Option<PropValue> {
        keys(self.cx, "secondary-z");
        self.prop("at")
    }
}

#[ui::test]
fn grouped_edits_are_one_undo_step_until_something_else_comes_between(cx: &mut TestAppContext) {
    let mut f = open(cx);
    for value in 1..=3 {
        assert!(f.grouped("drag", value));
    }
    // A settled edit between does not break the run.
    assert!(f.settled("done", 1));
    assert!(f.grouped("drag", 4));
    // Another key starts another step; so does any other local change.
    assert!(f.grouped("other", 5));
    assert!(f.edit(6));
    assert!(f.grouped("other", 7));
    settle(f.cx);
    assert_eq!(f.undo(), Some(PropValue::Int(6)));
    assert_eq!(f.undo(), Some(PropValue::Int(5)));
    assert_eq!(f.undo(), Some(PropValue::Int(4)));
    assert_eq!(f.undo(), None, "the four of the run were one step");
}

#[ui::test]
fn a_grouped_edit_that_changes_nothing_joins_nothing(cx: &mut TestAppContext) {
    let mut f = open(cx);
    assert!(f.edit(5));
    // The first event of a run at the value already there writes
    // nothing; the run starts with the next one.
    assert!(f.grouped("drag", 5));
    assert!(f.grouped("drag", 6));
    settle(f.cx);
    assert_eq!(f.undo(), Some(PropValue::Int(5)), "the earlier step was not joined");
    assert_eq!(f.undo(), None);
}

#[ui::test]
fn a_settled_edit_is_no_undo_step_and_goes_with_its_block(cx: &mut TestAppContext) {
    let mut f = open(cx);
    assert!(f.edit(5));
    assert!(f.settled("done", 1));
    settle(f.cx);
    assert_eq!(f.prop("done"), Some(PropValue::Int(1)));
    // Undo takes back the edit, not the settled value.
    assert_eq!(f.undo(), None);
    assert_eq!(f.prop("done"), Some(PropValue::Int(1)));
    // Undoing the step that made the block takes it away with it.
    keys(f.cx, "secondary-z");
    let (dial, view) = (f.dial, f.view.clone());
    let here = view.read_with(f.cx, |view, cx| view.state().read(cx).snapshot().contains(dial));
    assert!(!here);
    assert!(!f.settled("done", 2), "nothing settles into a block that is gone");
}

#[ui::test]
fn a_settled_edit_reaches_nothing_outside_its_block(cx: &mut TestAppContext) {
    let mut f = open(cx);
    let (handle, view) = (f.handle.clone(), f.view.clone());
    let other = view.read_with(f.cx, |view, cx| view.state().read(cx).snapshot().root()[0]);
    let outside = move |_: &mut CommandCx<'_>| Some(Edit::new().set_prop(other, "x", 1_i64));
    assert!(!f.cx.update(|_, cx| handle.settle(cx, outside)));
    let removes = move |cx: &mut CommandCx<'_>| Some(Edit::new().remove_block(cx.target()?));
    assert!(!f.cx.update(|_, cx| handle.settle(cx, removes)), "not its own block");
    let panics = |_: &mut CommandCx<'_>| -> Option<Edit> { panic!("the edit fails on purpose") };
    assert!(!f.cx.update(|_, cx| handle.settle(cx, panics)));
    let set_on_other = view.read_with(f.cx, |view, cx| {
        view.state().read(cx).snapshot().get(other).unwrap().props.get("x").cloned()
    });
    assert_eq!(set_on_other, None);
}

#[ui::test]
fn a_settled_edit_may_fill_in_what_it_inserts_under_its_block(cx: &mut TestAppContext) {
    let mut f = open(cx);
    let handle = f.handle.clone();
    let fill = |cx: &mut CommandCx<'_>| {
        let (dial, child) = (cx.target()?, cx.new_id());
        let props = editor_model::Props::new();
        let edit = Edit::new().insert_block(Some(dial), 0, child, "paragraph", props, "caption");
        Some(edit.set_tune(child, "background", "blue").add_mark(
            child,
            0..7,
            editor_model::Mark::Bold,
        ))
    };
    assert!(f.cx.update(|_, cx| handle.settle(cx, fill)));
    let (dial, view) = (f.dial, f.view.clone());
    let children = view
        .read_with(f.cx, |view, cx| view.state().read(cx).snapshot().children(Some(dial)).len());
    assert_eq!(children, 1);
}
