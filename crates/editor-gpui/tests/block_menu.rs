// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The handle beside each row and the block menu it opens.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, markdown, open, selection, settle};
use editor_gpui::{BlockAction, EditorView, turn_into_entries};
use editor_model::{BlockId, Position, Selection};
use ui::{Entity, Modifiers, Pixels, Point, VisualTestContext, point, px};

/// Where a row's handle sits: in the space left of its text.
fn handle_of(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) -> Point<Pixels> {
    let text = view.read_with(cx, |view, _| view.caret_point(Position::new(id, 0))).unwrap();
    text + point(px(-12.), px(8.))
}

fn press_handle(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) {
    let at = handle_of(view, id, cx);
    cx.simulate_click(at, Modifiers::none());
    settle(cx);
}

fn choose(view: &Entity<EditorView>, action: BlockAction, cx: &mut VisualTestContext) {
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.choose_block_action(action, cx));
    });
    settle(cx);
}

fn menu_open(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |view, cx| view.state().read(cx).block_menu().is_some())
}

#[ui::test]
fn the_handle_selects_its_block_and_opens_the_menu(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, "alpha\n\nbeta\n");
    let ids = blocks(&view, cx);
    press_handle(&view, ids[1], cx);
    assert!(menu_open(&view, cx), "pressing the handle opens the menu");
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![ids[1]]));
    assert!(view.read_with(cx, |view, _| view.block_menu_bounds()).is_some(), "it is drawn");
    assert_eq!(markdown(&view, cx), "alpha\n\nbeta\n", "opening it changes nothing");

    keys(cx, "escape");
    assert!(!menu_open(&view, cx), "Escape closes it");

    press_handle(&view, ids[0], cx);
    let text = view.read_with(cx, |view, _| view.caret_point(Position::new(ids[1], 2))).unwrap();
    cx.simulate_click(text + point(px(1.), px(4.)), Modifiers::none());
    settle(cx);
    assert!(!menu_open(&view, cx), "a press elsewhere closes it");
}

#[ui::test]
fn the_menu_turns_duplicates_moves_and_deletes(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, "alpha\n\nbeta\n");
    let ids = blocks(&view, cx);
    let heading = turn_into_entries(&editor_blocks::standard_registry())
        .iter()
        .position(|entry| entry.title == "Heading 1")
        .unwrap();

    press_handle(&view, ids[1], cx);
    choose(&view, BlockAction::TurnInto(heading), cx);
    assert_eq!(markdown(&view, cx), "alpha\n\n# beta\n");
    assert!(!menu_open(&view, cx), "choosing closes the menu");

    press_handle(&view, ids[0], cx);
    choose(&view, BlockAction::Duplicate, cx);
    assert_eq!(markdown(&view, cx), "alpha\n\nalpha\n\n# beta\n");
    let copy = blocks(&view, cx)[1];
    assert!(!ids.contains(&copy), "the copy is a block of its own");
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![copy]), "and comes out selected");

    press_handle(&view, ids[1], cx);
    choose(&view, BlockAction::MoveUp, cx);
    assert_eq!(markdown(&view, cx), "alpha\n\n# beta\n\nalpha\n");

    press_handle(&view, copy, cx);
    choose(&view, BlockAction::Delete, cx);
    assert_eq!(markdown(&view, cx), "alpha\n\n# beta\n");
    keys(cx, "secondary-z");
    assert_eq!(markdown(&view, cx), "alpha\n\n# beta\n\nalpha\n", "one undo step brings it back");
}

#[ui::test]
fn copy_link_puts_a_link_to_the_block_on_the_clipboard(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, "alpha\n\nbeta\n");
    let ids = blocks(&view, cx);
    press_handle(&view, ids[1], cx);
    // The row is the last of the menu; click it as a person would.
    let menu = view.read_with(cx, |view, _| view.block_menu_bounds()).expect("drawn");
    cx.simulate_click(point(menu.center().x, menu.bottom() - px(12.)), Modifiers::none());
    settle(cx);
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied, Some(editor_gpui::block_link(ids[1])));
    assert_eq!(copied.unwrap(), format!("#block-{:032x}", ids[1].0));
    assert!(!menu_open(&view, cx), "choosing closes the menu");
    assert_eq!(markdown(&view, cx), "alpha\n\nbeta\n", "the document is unchanged");
}

#[ui::test]
fn the_menu_offers_the_types_of_the_documents_own_registry(cx: &mut ui::TestAppContext) {
    use editor_blocks::{BlockSpec, normalizer, registry_of, standard};
    use editor_gpui::{EditorState, block_menu_rows};
    use editor_model::{BlockDraft, IdSource as _, Intent, Op, Transaction, kinds};
    use std::sync::Arc;
    use ui::AppContext as _;

    // A document whose registry has no headings and no quotes.
    let specs: Vec<Box<dyn BlockSpec>> = standard()
        .into_iter()
        .filter(|spec| ![kinds::HEADING, kinds::QUOTE].contains(&spec.name()))
        .collect();
    let registry = registry_of(&specs);
    let titles: Vec<&str> = turn_into_entries(&registry).iter().map(|e| e.title).collect();
    assert!(!titles.iter().any(|t| t.starts_with("Heading ") || *t == "Quote"), "{titles:?}");
    assert!(titles.contains(&"Bulleted list"));
    let rows = block_menu_rows(&registry, true);
    let standard_rows = block_menu_rows(&editor_blocks::standard_registry(), true);
    assert!(rows.len() < standard_rows.len());
    let first = turn_into_entries(&registry).remove(0);

    cx.update(|cx| {
        ui::init(cx);
        editor_gpui::init(cx);
    });
    let registry = Arc::new(registry);
    let (view, cx) = cx.add_window_view(move |_, cx| {
        let mut store = editor_store::Store::new(registry, 1);
        store.set_normalizer(normalizer());
        let block = BlockDraft::new(store.ids().next_id(), kinds::PARAGRAPH);
        let op = Op::InsertBlock { parent: None, index: 0, block };
        store.apply(&Transaction::new(Intent::Command).op(op), None).unwrap();
        let state = cx.new(|_| EditorState::over(store));
        EditorView::new(state, cx)
    });
    settle(cx);
    let id = blocks(&view, cx)[0];
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.open_block_menu(id, point(px(10.), px(10.)), cx);
            // Up from no row goes round to the last of the menu's rows.
            state.step_block_menu(false, cx);
        })
    });
    let selected =
        view.read_with(cx, |view, cx| view.state().read(cx).block_menu().unwrap().selected);
    assert_eq!(selected, Some(rows.len() - 1), "the rows are the document's, not the standard set");
    // Turning into the first type is the document's first type.
    view.update(cx, |view, cx| {
        view.state()
            .update(cx, |state, cx| state.choose_block_action(BlockAction::TurnInto(0), cx));
    });
    settle(cx);
    let kind = view.read_with(cx, |view, cx| {
        view.state().read(cx).snapshot().get(id).unwrap().kind.as_str().to_owned()
    });
    assert_eq!(kind, first.kind);
}

#[ui::test]
fn a_link_to_a_block_goes_to_it(cx: &mut ui::TestAppContext) {
    use editor_gpui::linked_block;
    let (view, cx) = open(cx, "go there\n\n---\n\nbeta\n");
    let ids = blocks(&view, cx);
    let link = editor_gpui::block_link(ids[2]);
    assert_eq!(linked_block(&link), Some(ids[2]));
    assert_eq!(linked_block(&format!("https://example.test/doc{link}")), Some(ids[2]));
    assert_eq!(linked_block("#block-12"), None, "32 hex digits only");
    assert_eq!(linked_block("https://example.test/"), None);

    // Command-click on a link to a block puts the caret there.
    let word = Selection::Text { anchor: Position::new(ids[0], 0), head: Position::new(ids[0], 2) };
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| assert!(state.set_link(&word, &link, cx)))
    });
    settle(cx);
    let on_link = view.read_with(cx, |view, _| view.caret_point(Position::new(ids[0], 1))).unwrap();
    let secondary = cx.update(|_, cx| Modifiers::secondary_key(cx));
    cx.simulate_click(on_link + point(px(0.), px(4.)), secondary);
    settle(cx);
    assert_eq!(selection(&view, cx), Selection::caret(ids[2], 0));

    // A block with no text is selected; a block not here changes nothing.
    let follow = |link: String, cx: &mut VisualTestContext| {
        view.update(cx, |view, cx| {
            view.state().update(cx, |state, cx| state.follow_block_link(&link, cx))
        })
    };
    assert!(follow(editor_gpui::block_link(ids[1]), cx));
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![ids[1]]));
    assert!(!follow(editor_gpui::block_link(BlockId(7)), cx));
    assert_eq!(selection(&view, cx), Selection::Blocks(vec![ids[1]]));
    assert_eq!(markdown(&view, cx), format!("[go]({link}) there\n\n---\n\nbeta\n"));
}

#[ui::test]
fn the_menu_sets_and_clears_a_background(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, "alpha\n\nbeta\n");
    let ids = blocks(&view, cx);
    let background = |view: &Entity<EditorView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |view, cx| {
            let doc = view.state().read(cx).snapshot();
            let tune = doc.get(ids[1]).unwrap().tunes.get(editor_blocks::BACKGROUND_TUNE).cloned();
            tune.and_then(|value| value.as_text().map(str::to_owned))
        })
    };
    press_handle(&view, ids[1], cx);
    choose(&view, BlockAction::Background(Some(1)), cx);
    assert_eq!(background(&view, cx).as_deref(), Some("yellow"));
    assert!(!menu_open(&view, cx), "choosing closes the menu");
    // One undo step takes it away again; the text never changed.
    keys(cx, "secondary-z");
    assert_eq!(background(&view, cx), None);
    keys(cx, "secondary-shift-z");
    assert_eq!(background(&view, cx).as_deref(), Some("yellow"));
    press_handle(&view, ids[1], cx);
    choose(&view, BlockAction::Background(None), cx);
    assert_eq!(background(&view, cx), None);
    assert_eq!(markdown(&view, cx), "alpha\n\nbeta\n");
}

#[ui::test]
fn keys_reach_a_background_and_enter_sets_it(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, "alpha\n\nbeta\n");
    let ids = blocks(&view, cx);
    press_handle(&view, ids[0], cx);
    let rows = editor_gpui::block_menu_rows(&editor_blocks::standard_registry(), true);
    let last = rows.iter().rposition(|(_, action)| matches!(action, BlockAction::Background(_)));
    for _ in 0..=last.unwrap() {
        keys(cx, "down");
    }
    let chosen = view.read_with(cx, |view, cx| view.state().read(cx).selected_block_action());
    assert_eq!(chosen, Some(BlockAction::Background(Some(5))));
    keys(cx, "enter");
    let tune = view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        doc.get(ids[0]).unwrap().tunes.get(editor_blocks::BACKGROUND_TUNE).cloned()
    });
    assert_eq!(tune.as_ref().and_then(|value| value.as_text()), Some("cyan"));
}

#[ui::test]
fn keys_scroll_the_moved_to_row_into_view(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, "alpha\n\nbeta\n");
    // Short enough that the menu holds only some of its rows.
    cx.simulate_resize(ui::size(px(480.), px(240.)));
    settle(cx);
    let ids = blocks(&view, cx);
    press_handle(&view, ids[0], cx);
    let count = editor_gpui::block_menu_rows(&editor_blocks::standard_registry(), true).len();
    let shows = |cx: &mut VisualTestContext, index: usize| {
        let menu = cx.update(|_, cx| view.read(cx).block_menu_bounds()).expect("drawn");
        let selector: &'static str = format!("block-menu-row-{index}").leak();
        let row = cx.debug_bounds(selector).expect("the row is drawn");
        eprintln!(
            "{index}: row {:?}..{:?} menu {:?}..{:?}",
            row.top(),
            row.bottom(),
            menu.top(),
            menu.bottom()
        );
        row.top() >= menu.top() && row.bottom() <= menu.bottom()
    };
    assert!(!shows(cx, count - 1), "the last row starts out of view");

    // Up from no row goes round to the last.
    keys(cx, "up");
    assert!(shows(cx, count - 1), "the last row is scrolled into view");
    keys(cx, "down");
    assert!(shows(cx, 0), "and round to the first again");
    for index in 1..count {
        keys(cx, "down");
        assert!(shows(cx, index), "row {index} shows when a key moves to it");
    }
}
