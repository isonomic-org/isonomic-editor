// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An app's view of a block type without text: it draws the block,
//! edits it through its handle, and when it panics or is too slow the
//! block falls back to the unknown-block row while the editor keeps
//! working. Time is a manual clock, moved by the slow view itself.

extern crate ui as gpui;

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use common::{keys, markdown, selection, settle, type_text};
use editor_blocks::{BlockSpec, Specs};
use editor_gpui::extend::{
    BlockCx, BlockHandle, BlockSelection, BlockView, BlockViews, CommandCx, Edit, Fault, FaultKind,
    ManualClock,
};
use editor_gpui::{EditorEvent, EditorState, EditorView, Preset};
use editor_model::{
    BlockDraft, BlockId, BlockKind, BlockSchema, ChildPolicy, ContentKind, IdSource as _, Intent,
    Op, Position, PropDef, PropRule, PropType, PropValue, Selection, Transaction,
};
use ui::{
    AnyElement, App, AppContext as _, Entity, Focusable as _, IntoElement as _, ParentElement as _,
    Styled as _, Subscription, TestAppContext, VisualTestContext, Window, div,
};
use ui::{Modifiers, point, px};

const COUNTER: &str = "acme.counter";

struct Counter;

impl BlockSpec for Counter {
    fn name(&self) -> &'static str {
        COUNTER
    }

    fn schema(&self) -> BlockSchema {
        let count = PropDef::new("count", PropType::Int, PropValue::Int(0))
            .rule(PropRule::Range { min: 0.0, max: 100.0 });
        BlockSchema::new(COUNTER, ContentKind::None, ChildPolicy::None).prop(count)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Behave {
    Draw,
    Panic,
    /// Takes 60 ms of the manual clock.
    Slow,
}

/// What the view saw, for the test to read.
#[derive(Default)]
struct Seen {
    renders: Cell<u32>,
    count: Cell<i64>,
    handle: RefCell<Option<BlockHandle>>,
    selected: Cell<bool>,
    read_only: Cell<bool>,
    state: RefCell<Option<Entity<u32>>>,
}

struct CounterView {
    behave: Rc<Cell<Behave>>,
    seen: Rc<Seen>,
    clock: ManualClock,
}

impl BlockView for CounterView {
    fn render(&self, block: &BlockCx<'_>, _: &mut Window, cx: &mut App) -> AnyElement {
        self.seen.renders.set(self.seen.renders.get() + 1);
        match self.behave.get() {
            Behave::Panic => panic!("the counter's view fails on purpose"),
            Behave::Slow => self.clock.advance(Duration::from_millis(60)),
            Behave::Draw => {}
        }
        let count = block.prop("count").and_then(PropValue::as_int).unwrap_or(-1);
        self.seen.count.set(count);
        self.seen.handle.replace(Some(block.handle()));
        self.seen.selected.set(*block.selection() == BlockSelection::Block);
        self.seen.read_only.set(block.is_read_only());
        self.seen.state.replace(Some(block.state::<u32>(cx)));
        let theme = block.theme();
        div().text_color(theme.foreground).child(format!("Count: {count}")).into_any_element()
    }
}

struct Fixture<'a> {
    view: Entity<EditorView>,
    cx: &'a mut VisualTestContext,
    counter: BlockId,
    behave: Rc<Cell<Behave>>,
    seen: Rc<Seen>,
    heard: Rc<RefCell<Vec<Fault>>>,
    _events: Subscription,
}

/// `before`, a counter, `after`, in a window whose views are timed by
/// a manual clock.
fn open(cx: &mut TestAppContext, keep_slow: bool) -> Fixture<'_> {
    cx.update(|cx| {
        ui::init(cx);
        editor_gpui::init(cx);
    });
    let specs = Specs::with(vec![Box::new(Counter)]).unwrap();
    let (behave, seen, clock) =
        (Rc::new(Cell::new(Behave::Draw)), Rc::<Seen>::default(), ManualClock::new());
    let counter_view =
        CounterView { behave: behave.clone(), seen: seen.clone(), clock: clock.clone() };
    let views = BlockViews::new(
        vec![(BlockKind::new(COUNTER), Rc::new(counter_view))],
        Rc::new(clock),
        keep_slow,
    );
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| EditorState::from_markdown_with(specs, "before\n\nafter\n", 1, cx));
        let mut view = EditorView::new(state, cx);
        view.set_views(views, cx);
        let focus = view.focus_handle(cx);
        window.focus(&focus, cx);
        view
    });
    let state = view.read_with(vcx, |view, _| view.state().clone());
    let counter = state.update(vcx, |state, cx| {
        let id = state.store_mut().ids().next_id();
        let block = BlockDraft::new(id, COUNTER);
        let tx =
            Transaction::new(Intent::Command).op(Op::InsertBlock { parent: None, index: 1, block });
        assert!(state.apply(tx, cx));
        id
    });
    let heard: Rc<RefCell<Vec<Fault>>> = Rc::default();
    let log = heard.clone();
    let _events = vcx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &EditorEvent, _| {
            if let EditorEvent::Faulted(fault) = event {
                log.borrow_mut().push(fault.clone());
            }
        })
    });
    settle(vcx);
    Fixture { view, cx: vcx, counter, behave, seen, heard, _events }
}

impl Fixture<'_> {
    /// Draws one more frame of the editor.
    fn frame(&mut self) {
        self.view.update(self.cx, |_, cx| cx.notify());
        settle(self.cx);
    }

    fn drawn_by_view(&mut self) -> bool {
        let id = self.counter;
        self.view.read_with(self.cx, |view, _| view.drawn_by_view(id))
    }

    fn faults(&mut self) -> Vec<(FaultKind, u32)> {
        let faults = self.view.read_with(self.cx, |view, _| view.faults());
        faults.iter().map(|fault| (fault.fault, fault.count)).collect()
    }

    fn suspended(&mut self) -> bool {
        self.view.read_with(self.cx, |view, _| view.is_suspended(&BlockKind::new(COUNTER)))
    }

    fn handle(&self) -> BlockHandle {
        self.seen.handle.borrow().clone().expect("drawn once")
    }

    fn set_count(&mut self, count: i64) -> bool {
        let handle = self.handle();
        self.cx.update(|_, cx| handle.set_prop(cx, "count", count))
    }

    fn stored_count(&mut self) -> Option<PropValue> {
        let id = self.counter;
        self.view.read_with(self.cx, |view, cx| {
            view.state().read(cx).snapshot().get(id).unwrap().props.get("count").cloned()
        })
    }

    /// Presses the middle of the counter's row.
    fn press_row(&mut self) {
        let id = self.counter;
        let row = self.view.read_with(self.cx, |view, _| view.row_bounds(id)).expect("a row");
        self.cx.simulate_click(row.center(), Modifiers::none());
        settle(self.cx);
    }

    fn state(&self) -> Entity<EditorState> {
        self.view.read_with(&*self.cx, |view, _| view.state().clone())
    }
}

#[ui::test]
fn a_view_draws_its_block_and_edits_it_through_its_handle(cx: &mut TestAppContext) {
    let mut f = open(cx, false);
    assert!(f.drawn_by_view(), "the counter is drawn by its view");
    assert!(f.seen.renders.get() >= 1);
    assert_eq!(f.seen.count.get(), 0, "a missing property reads as its default");
    let first = f.seen.state.borrow().clone().unwrap();
    f.frame();
    assert_eq!(f.seen.state.borrow().clone().unwrap(), first, "its own state is kept");

    assert!(f.set_count(5));
    settle(f.cx);
    assert_eq!(f.stored_count(), Some(PropValue::Int(5)));
    assert_eq!(f.seen.count.get(), 5, "drawn again with the new value");

    let state = f.state();
    state.update(f.cx, |state, cx| state.undo(cx));
    settle(f.cx);
    assert_eq!(f.stored_count(), None, "one undo step takes the edit back");

    // A press on its row selects it whole.
    let id = f.counter;
    let (row, start) = f.view.read_with(f.cx, |view, _| view.row_start(id)).expect("a row");
    f.cx.simulate_click(point(start + px(8.), row.center().y), Modifiers::none());
    settle(f.cx);
    assert_eq!(common::selection(&f.view, f.cx), Selection::Blocks(vec![id]));
    assert!(f.seen.selected.get());
    let before = f.state().read_with(f.cx, |state, _| state.snapshot().root()[0]);
    f.state().update(f.cx, |state, cx| state.select(Selection::caret(before, 0), cx));
    settle(f.cx);
    assert!(!f.seen.selected.get());

    // Selecting it whole through the handle.
    let handle = f.handle();
    assert!(f.cx.update(|_, cx| handle.select(cx)));
    settle(f.cx);
    assert!(f.seen.selected.get());

    state.update(f.cx, |state, cx| state.set_preset(Preset::ReadOnly, cx));
    settle(f.cx);
    assert!(f.seen.read_only.get());
    assert!(!f.set_count(7), "a read-only editor refuses every edit");
    assert!(f.faults().is_empty());
}

#[ui::test]
fn a_view_that_panics_falls_back_and_the_editor_keeps_working(cx: &mut TestAppContext) {
    let mut f = open(cx, false);
    assert!(f.drawn_by_view());
    let handle = f.handle();
    f.behave.set(Behave::Panic);
    f.frame();
    assert!(!f.drawn_by_view(), "drawn as an unknown block");
    assert_eq!(f.faults(), vec![(FaultKind::Panicked, 1)]);
    assert_eq!(f.heard.borrow().len(), 1, "subscribers hear of it once");

    // The block is not retried until it changes, and stays a row of
    // its own: a press on it selects it.
    let renders = f.seen.renders.get();
    f.frame();
    f.frame();
    assert_eq!(f.seen.renders.get(), renders);
    f.press_row();
    assert_eq!(selection(&f.view, f.cx), Selection::Blocks(vec![f.counter]));

    // Typing elsewhere still works, and the data is untouched.
    let state = f.state();
    let before = state.read_with(f.cx, |state, _| state.snapshot().root()[0]);
    let end = Position::new(before, "before".len());
    state.update(f.cx, |state, cx| state.select(Selection::caret(end.block, end.offset), cx));
    type_text(f.cx, "!");
    assert!(markdown(&f.view, f.cx).starts_with("before!\n"));

    // A change gives the view another try; three panics suspend it.
    assert!(f.cx.update(|_, cx| handle.set_prop(cx, "count", 1)));
    settle(f.cx);
    assert!(f.seen.renders.get() > renders, "tried again after a change");
    assert!(!f.suspended());
    assert!(f.cx.update(|_, cx| handle.set_prop(cx, "count", 2)));
    settle(f.cx);
    assert!(f.suspended(), "three panics suspend the type");
    f.frame();
    f.press_row();
    assert_eq!(selection(&f.view, f.cx), Selection::Blocks(vec![f.counter]));
    assert_eq!(f.faults(), vec![(FaultKind::Panicked, 3), (FaultKind::Suspended, 1)]);
    assert_eq!(f.stored_count(), Some(PropValue::Int(2)), "a fault costs the view, not the data");

    f.behave.set(Behave::Draw);
    let kind = BlockKind::new(COUNTER);
    assert!(f.view.update(f.cx, |view, cx| view.resume(&kind, cx)));
    settle(f.cx);
    assert!(f.drawn_by_view(), "resumed");
    assert_eq!(f.seen.count.get(), 2);
}

#[ui::test]
fn strikes_in_three_frames_suspend_a_slow_view_until_it_is_resumed(cx: &mut TestAppContext) {
    let mut f = open(cx, false);
    f.behave.set(Behave::Slow);
    // A step of the window may draw more than one frame, so step until
    // the third strike, and never more than three steps.
    f.frame();
    assert!(!f.suspended(), "{:?}", f.faults());
    for _ in 0..2 {
        if !f.suspended() {
            f.frame();
        }
    }
    assert!(f.suspended());
    f.frame();
    assert!(!f.drawn_by_view(), "drawn as an unknown block once suspended");
    let faults = f.faults();
    assert!(faults.contains(&(FaultKind::Suspended, 1)), "{faults:?}");
    assert!(faults.contains(&(FaultKind::Stalled, 3)), "three strikes and no more: {faults:?}");
    let heard: Vec<FaultKind> = f.heard.borrow().iter().map(|fault| fault.fault).collect();
    assert_eq!(heard, vec![FaultKind::Slow, FaultKind::Stalled, FaultKind::Suspended]);

    let renders = f.seen.renders.get();
    f.frame();
    assert_eq!(f.seen.renders.get(), renders, "a suspended view is not called");

    f.behave.set(Behave::Draw);
    let kind = BlockKind::new(COUNTER);
    assert!(f.view.update(f.cx, |view, cx| view.resume(&kind, cx)));
    settle(f.cx);
    assert!(f.drawn_by_view());
    assert!(!f.suspended());
}

#[ui::test]
fn keep_slow_views_counts_slowness_but_never_suspends(cx: &mut TestAppContext) {
    let mut f = open(cx, true);
    f.behave.set(Behave::Slow);
    for _ in 0..4 {
        f.frame();
    }
    assert!(!f.suspended());
    assert!(f.drawn_by_view());
    assert!(f.faults().iter().any(|(kind, n)| *kind == FaultKind::Stalled && *n >= 4));
}

#[ui::test]
fn a_handle_refuses_what_the_block_may_not_hold_and_a_block_that_is_gone(cx: &mut TestAppContext) {
    let mut f = open(cx, false);
    let handle = f.handle();
    assert!(!f.set_count(500), "past the rule's range: refused");
    assert_eq!(f.stored_count(), None, "nothing changed");
    assert!(!f.cx.update(|_, cx| handle.set_prop(cx, "$version", 1)), "the editor's own key");
    assert!(!f.cx.update(|_, cx| handle.clear_prop(cx, "$version")));
    // Its block removed, the handle changes nothing.
    let id = f.counter;
    let removed = f.state().update(f.cx, |state, cx| {
        state.apply(Transaction::new(Intent::Command).op(Op::RemoveBlock { id }), cx)
    });
    assert!(removed);
    settle(f.cx);
    assert!(!f.cx.update(|_, cx| handle.set_prop(cx, "count", 1)));
    assert!(!f.cx.update(|_, cx| handle.select(cx)));
}

/// Adds the number it is given to the target counter's count.
struct Bump;

impl editor_gpui::extend::BlockCommand for Bump {
    fn name(&self) -> &str {
        "acme.counter.bump"
    }

    fn run(
        &self,
        cx: &mut editor_gpui::extend::CommandCx<'_>,
        args: &PropValue,
    ) -> Option<editor_gpui::extend::Edit> {
        let id = cx.target()?;
        let now = cx.document().block_ref(id)?.prop("count")?.as_int()?;
        let next = now + args.as_int()?;
        Some(editor_gpui::extend::Edit::new().set_prop(id, "count", next))
    }
}

#[ui::test]
fn a_handle_edits_and_runs_commands_on_its_block(cx: &mut TestAppContext) {
    let mut f = open(cx, false);
    let commands = editor_gpui::extend::Commands::new(vec![std::sync::Arc::new(Bump)]).unwrap();
    f.state().update(f.cx, |state, _| state.set_commands(commands));
    let handle = f.handle();
    let edit = |cx: &mut editor_gpui::extend::CommandCx<'_>| {
        let id = cx.target()?;
        assert!(cx.document().contains(id));
        Some(editor_gpui::extend::Edit::new().set_prop(id, "count", 3))
    };
    assert!(f.cx.update(|_, cx| handle.edit(cx, edit)));
    assert_eq!(f.stored_count(), Some(PropValue::Int(3)));
    assert!(f.cx.update(|_, cx| handle.run(cx, "acme.counter.bump", 4)));
    assert_eq!(f.stored_count(), Some(PropValue::Int(7)));

    // No edit, an unknown command, a value the rule refuses: nothing.
    assert!(!f.cx.update(|_, cx| handle.edit(cx, |_| None)));
    assert!(!f.cx.update(|_, cx| handle.edit(cx, |_| panic!("the edit fails on purpose"))));
    assert!(!f.cx.update(|_, cx| handle.run(cx, "acme.counter.other", 1)));
    assert!(!f.cx.update(|_, cx| handle.run(cx, "acme.counter.bump", 500)));
    assert_eq!(f.stored_count(), Some(PropValue::Int(7)));

    // A new block's ID comes from the context.
    let add = |cx: &mut editor_gpui::extend::CommandCx<'_>| {
        let (id, at) = (cx.new_id(), cx.document().children(None).len());
        let props = editor_model::Props::new();
        Some(editor_gpui::extend::Edit::new().insert_block(None, at, id, "paragraph", props, "new"))
    };
    assert!(f.cx.update(|_, cx| handle.edit(cx, add)));
    assert!(markdown(&f.view, f.cx).ends_with("new\n"));
    keys(f.cx, "secondary-z");

    // Each edit was one undo step.
    keys(f.cx, "secondary-z");
    assert_eq!(f.stored_count(), Some(PropValue::Int(3)));
    keys(f.cx, "secondary-z");
    assert_eq!(f.stored_count(), None);

    // Read-only, or once the block is gone: nothing.
    let state = f.state();
    state.update(f.cx, |state, cx| state.set_preset(Preset::ReadOnly, cx));
    assert!(!f.cx.update(|_, cx| handle.run(cx, "acme.counter.bump", 1)));
    assert!(!f.cx.update(|_, cx| handle.edit(cx, edit)));
    state.update(f.cx, |state, cx| state.set_preset(Preset::Document, cx));
    let id = f.counter;
    state.update(f.cx, |state, cx| {
        let tx = Transaction::new(Intent::Command).op(Op::RemoveBlock { id });
        assert!(state.apply(tx, cx));
    });
    assert!(!f.cx.update(|_, cx| handle.run(cx, "acme.counter.bump", 1)));
}

fn set_count(id: BlockId, count: i64) -> impl FnOnce(&mut CommandCx<'_>) -> Option<Edit> {
    move |_| Some(Edit::new().set_prop(id, "count", count))
}

#[ui::test]
fn grouped_edits_are_one_undo_step_until_something_else_comes_between(cx: &mut TestAppContext) {
    let mut f = open(cx, false);
    let (handle, id) = (f.handle(), f.counter);
    for count in 1..=3 {
        assert!(f.cx.update(|_, cx| handle.edit_grouped(cx, "drag", set_count(id, count))));
    }
    // Another key starts another step; so does any other local change.
    assert!(f.cx.update(|_, cx| handle.edit_grouped(cx, "other", set_count(id, 4))));
    assert!(f.set_count(5));
    assert!(f.cx.update(|_, cx| handle.edit_grouped(cx, "other", set_count(id, 6))));
    settle(f.cx);
    let undo = |f: &mut Fixture<'_>| {
        keys(f.cx, "secondary-z");
        f.stored_count()
    };
    assert_eq!(undo(&mut f), Some(PropValue::Int(5)));
    assert_eq!(undo(&mut f), Some(PropValue::Int(4)));
    assert_eq!(undo(&mut f), Some(PropValue::Int(3)));
    assert_eq!(undo(&mut f), None, "the three of a run were one step");
}

#[ui::test]
fn a_settled_edit_is_no_undo_step_and_goes_with_its_block(cx: &mut TestAppContext) {
    let mut f = open(cx, false);
    let (handle, id) = (f.handle(), f.counter);
    assert!(f.set_count(5));
    assert!(
        f.cx.update(|_, cx| handle.settle(cx, |_| Some(Edit::new().set_prop(id, "done", true))))
    );
    settle(f.cx);
    let done = |f: &mut Fixture<'_>| {
        f.view.read_with(f.cx, |view, cx| {
            view.state().read(cx).snapshot().get(id).and_then(|b| b.props.get("done").cloned())
        })
    };
    assert_eq!(done(&mut f), Some(PropValue::Bool(true)));
    // Undo takes back the count, not the settled value.
    keys(f.cx, "secondary-z");
    assert_eq!(f.stored_count(), None);
    assert_eq!(done(&mut f), Some(PropValue::Bool(true)));
    // Undoing the step that made the block takes it away, settled
    // value and all.
    keys(f.cx, "secondary-z");
    let here = f.view.read_with(f.cx, |view, cx| view.state().read(cx).snapshot().contains(id));
    assert!(!here);
    // Nothing settles into a block that is gone, nor a panicking edit.
    assert!(
        !f.cx.update(|_, cx| handle.settle(cx, |_| Some(Edit::new().set_prop(id, "done", false))))
    );
}
