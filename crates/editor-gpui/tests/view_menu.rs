// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rows an app's view adds to its block's menu: between the types to
//! turn into and the editor's own rows, each running a command on the
//! block as one undo step; a row not enabled, or whose command is not
//! registered, does nothing; a view that panics adds none.

extern crate ui as gpui;

mod common;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use common::{keys, settle};
use editor_blocks::{BlockSpec, Specs};
use editor_gpui::extend::{
    BlockCommand, BlockCx, BlockView, BlockViews, CommandCx, Commands, Edit, MOST_MENU_ITEMS,
    ManualClock, MenuItem,
};
use editor_gpui::{BlockAction, EditorState, EditorView};
use editor_model::{
    BlockDraft, BlockId, BlockKind, BlockSchema, ChildPolicy, ContentKind, IdSource as _, Intent,
    Op, PropDef, PropType, PropValue, Transaction,
};
use ui::{
    AnyElement, App, AppContext as _, Entity, Focusable as _, IntoElement as _, ParentElement as _,
    TestAppContext, VisualTestContext, Window, div, point, px,
};

const LAMP: &str = "acme.lamp";
const TOGGLE: &str = "acme.lamp.toggle";

struct Lamp;

impl BlockSpec for Lamp {
    fn name(&self) -> &'static str {
        LAMP
    }

    fn schema(&self) -> BlockSchema {
        let on = PropDef::new("on", PropType::Bool, PropValue::Bool(false));
        BlockSchema::new(LAMP, ContentKind::None, ChildPolicy::None).prop(on)
    }
}

/// Turns the target lamp on or off.
struct Toggle;

impl BlockCommand for Toggle {
    fn name(&self) -> &str {
        TOGGLE
    }

    fn run(&self, cx: &mut CommandCx<'_>, _: &PropValue) -> Option<Edit> {
        let id = cx.target()?;
        let on = cx.document().block_ref(id)?.prop("on")?.as_bool()?;
        Some(Edit::new().set_prop(id, "on", !on))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Menu {
    Rows,
    Many,
    Panic,
}

struct LampView {
    menu: Rc<Cell<Menu>>,
}

impl BlockView for LampView {
    fn render(&self, block: &BlockCx<'_>, _: &mut Window, _: &mut App) -> AnyElement {
        let on = block.prop("on").and_then(PropValue::as_bool).unwrap_or(false);
        div().child(if on { "On" } else { "Off" }).into_any_element()
    }

    fn menu(&self, block: &BlockCx<'_>) -> Vec<MenuItem> {
        let on = block.prop("on").and_then(PropValue::as_bool).unwrap_or(false);
        match self.menu.get() {
            Menu::Rows => vec![
                MenuItem::new("Light", TOGGLE).checked(on),
                MenuItem::new("Dim", TOGGLE).enabled(false),
                MenuItem::new("Paint", "acme.lamp.paint"),
            ],
            Menu::Many => (0..40).map(|at| MenuItem::new(format!("Row {at}"), TOGGLE)).collect(),
            Menu::Panic => panic!("the menu fails on purpose"),
        }
    }
}

struct Fixture<'a> {
    view: Entity<EditorView>,
    cx: &'a mut VisualTestContext,
    lamp: BlockId,
    menu: Rc<Cell<Menu>>,
}

fn open(cx: &mut TestAppContext) -> Fixture<'_> {
    cx.update(|cx| {
        ui::init(cx);
        editor_gpui::init(cx);
    });
    let specs = Specs::with(vec![Box::new(Lamp)]).unwrap();
    let menu = Rc::new(Cell::new(Menu::Rows));
    let lamp_view = LampView { menu: menu.clone() };
    let views = BlockViews::new(
        vec![(BlockKind::new(LAMP), Rc::new(lamp_view))],
        Rc::new(ManualClock::new()),
        false,
    );
    let commands = Commands::new(vec![Arc::new(Toggle)]).unwrap();
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| {
            let mut state = EditorState::from_markdown_with(specs, "before\n", 1, cx);
            state.set_commands(commands);
            state
        });
        let mut view = EditorView::new(state, cx);
        view.set_views(views, cx);
        let focus = view.focus_handle(cx);
        window.focus(&focus, cx);
        view
    });
    let state = view.read_with(vcx, |view, _| view.state().clone());
    let lamp = state.update(vcx, |state, cx| {
        let id = state.store_mut().ids().next_id();
        let block = BlockDraft::new(id, LAMP);
        let tx =
            Transaction::new(Intent::Command).op(Op::InsertBlock { parent: None, index: 1, block });
        assert!(state.apply(tx, cx));
        id
    });
    settle(vcx);
    Fixture { view, cx: vcx, lamp, menu }
}

impl Fixture<'_> {
    fn open_menu(&mut self) {
        let lamp = self.lamp;
        self.view.update(self.cx, |view, cx| {
            view.state()
                .update(cx, |state, cx| state.open_block_menu(lamp, point(px(10.), px(10.)), cx))
        });
        settle(self.cx);
    }

    fn rows(&mut self) -> Vec<(String, BlockAction)> {
        self.view.read_with(self.cx, |view, cx| {
            let rows = view.state().read(cx).open_block_menu_rows();
            rows.into_iter().map(|(title, action)| (title.to_string(), action)).collect()
        })
    }

    fn choose(&mut self, action: BlockAction) -> bool {
        let chosen = self.view.update(self.cx, |view, cx| {
            view.state().update(cx, |state, cx| state.choose_block_action(action, cx))
        });
        settle(self.cx);
        chosen
    }

    fn on(&mut self) -> Option<PropValue> {
        let id = self.lamp;
        self.view.read_with(self.cx, |view, cx| {
            view.state().read(cx).snapshot().get(id).unwrap().props.get("on").cloned()
        })
    }
}

#[ui::test]
fn a_views_rows_run_their_commands_on_the_block(cx: &mut TestAppContext) {
    let mut f = open(cx);
    f.open_menu();
    let rows = f.rows();
    let titles: Vec<&str> = rows.iter().map(|(title, _)| title.as_str()).collect();
    assert_eq!(&titles[..3], ["Light", "Dim", "Paint"], "first, as it has no text to turn");
    assert_eq!(titles[3], "No background", "then the editor's own rows");
    assert!(f.choose(BlockAction::Custom(0)));
    assert_eq!(f.on(), Some(PropValue::Bool(true)));

    // Not enabled, or a command nobody registered: nothing.
    f.open_menu();
    assert!(!f.choose(BlockAction::Custom(1)));
    f.open_menu();
    assert!(!f.choose(BlockAction::Custom(2)));
    assert_eq!(f.on(), Some(PropValue::Bool(true)));

    // One undo step.
    keys(f.cx, "secondary-z");
    assert_eq!(f.on(), None);
}

#[ui::test]
fn keys_reach_a_views_row_and_enter_runs_it(cx: &mut TestAppContext) {
    let mut f = open(cx);
    f.open_menu();
    keys(f.cx, "down");
    let chosen = f.view.read_with(f.cx, |view, cx| view.state().read(cx).selected_block_action());
    assert_eq!(chosen, Some(BlockAction::Custom(0)));
    keys(f.cx, "enter");
    assert_eq!(f.on(), Some(PropValue::Bool(true)));
}

#[ui::test]
fn too_many_rows_are_cut_and_a_menu_that_panics_adds_none(cx: &mut TestAppContext) {
    let mut f = open(cx);
    f.menu.set(Menu::Many);
    f.open_menu();
    let custom =
        f.rows().iter().filter(|(_, action)| matches!(action, BlockAction::Custom(_))).count();
    assert_eq!(custom, MOST_MENU_ITEMS);
    f.view.update(f.cx, |view, cx| view.state().update(cx, |state, cx| state.close_block_menu(cx)));

    f.menu.set(Menu::Panic);
    f.open_menu();
    let rows = f.rows();
    assert!(!rows.iter().any(|(_, action)| matches!(action, BlockAction::Custom(_))));
    assert!(rows.iter().any(|(title, _)| title == "Delete"), "the menu still works");
    let faults = f.view.read_with(f.cx, |view, _| view.faults());
    assert_eq!(faults.len(), 1);
}
