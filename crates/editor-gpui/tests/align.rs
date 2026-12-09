// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The alignment tune: the block menu sets it, the rows of a block's
//! text sit where it says, and carets and clicks follow the rows.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, markdown, open, selection, settle};
use editor_blocks::ALIGN_TUNE;
use editor_gpui::{BlockAction, EditorView};
use editor_model::{BlockId, Position, Selection};
use ui::{
    Entity, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point, VisualTestContext, point, px,
};

const CENTER: BlockAction = BlockAction::Align(1);
const END: BlockAction = BlockAction::Align(2);
const JUSTIFY: BlockAction = BlockAction::Align(3);

fn align(view: &Entity<EditorView>, id: BlockId, action: BlockAction, cx: &mut VisualTestContext) {
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.open_block_menu(id, point(px(10.), px(10.)), cx);
            assert!(state.choose_block_action(action, cx), "the tune is set");
        })
    });
    settle(cx);
}

fn tune(view: &Entity<EditorView>, id: BlockId, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |view, cx| {
        let doc = view.state().read(cx).snapshot();
        let value = doc.get(id)?.tunes.get(ALIGN_TUNE)?.as_text()?.to_owned();
        Some(value)
    })
}

fn caret(view: &Entity<EditorView>, cx: &mut VisualTestContext, at: Position) -> Point<Pixels> {
    view.read_with(cx, |view, _| view.caret_point(at)).unwrap()
}

fn click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    let button = MouseButton::Left;
    cx.simulate_event(MouseDownEvent {
        position: at,
        button,
        click_count: 1,
        ..Default::default()
    });
    cx.simulate_event(MouseUpEvent { position: at, button, click_count: 1, ..Default::default() });
    settle(cx);
}

fn close(a: Pixels, b: Pixels) -> bool {
    (a - b).abs() <= px(2.)
}

#[ui::test]
fn the_menu_sets_and_clears_the_alignment(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, "alpha\n\n```\ncode\n```\n");
    let ids = blocks(&view, cx);
    align(&view, ids[0], CENTER, cx);
    assert_eq!(tune(&view, ids[0], cx).as_deref(), Some("center"));
    // One undo step takes it away again; the text never changed.
    keys(cx, "secondary-z");
    assert_eq!(tune(&view, ids[0], cx), None);
    keys(cx, "secondary-shift-z");
    assert_eq!(tune(&view, ids[0], cx).as_deref(), Some("center"));
    align(&view, ids[0], JUSTIFY, cx);
    assert_eq!(tune(&view, ids[0], cx).as_deref(), Some("justify"));
    // Start is no alignment at all.
    align(&view, ids[0], BlockAction::Align(0), cx);
    assert_eq!(tune(&view, ids[0], cx), None);
    assert_eq!(markdown(&view, cx), "alpha\n\n```\ncode\n```\n");

    // Code keeps its own layout: its menu has no alignment rows.
    let rows = view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.open_block_menu(ids[1], point(px(10.), px(10.)), cx);
            (0..64)
                .map_while(|_| {
                    state.step_block_menu(true, cx);
                    state.selected_block_action()
                })
                .take_while(|action| *action != BlockAction::CopyLink)
                .collect::<Vec<_>>()
        })
    });
    assert!(rows.contains(&BlockAction::Background(None)));
    assert!(!rows.iter().any(|action| matches!(action, BlockAction::Align(_))));
    let text_rows = editor_gpui::block_menu_rows(&editor_blocks::standard_registry(), true);
    assert!(text_rows.iter().any(|(_, action)| *action == JUSTIFY));
}

#[ui::test]
fn keys_reach_an_alignment_and_enter_sets_it(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, "alpha\n");
    let ids = blocks(&view, cx);
    view.update(cx, |view, cx| {
        view.state()
            .update(cx, |state, cx| state.open_block_menu(ids[0], point(px(10.), px(10.)), cx))
    });
    settle(cx);
    let rows = editor_gpui::block_menu_rows(&editor_blocks::standard_registry(), true);
    let center = rows.iter().position(|(_, action)| *action == CENTER).expect("a center row");
    for _ in 0..=center {
        keys(cx, "down");
    }
    let chosen = view.read_with(cx, |view, cx| view.state().read(cx).selected_block_action());
    assert_eq!(chosen, Some(CENTER));
    keys(cx, "enter");
    assert_eq!(tune(&view, ids[0], cx).as_deref(), Some("center"));
}

#[ui::test]
fn centred_and_end_text_moves_its_carets_and_clicks_find_them(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, "alpha beta\n\nalpha beta\n\nalpha beta\n");
    let ids = blocks(&view, cx);
    let start = |cx: &mut VisualTestContext, id| caret(&view, cx, Position::new(id, 0));
    let end = |cx: &mut VisualTestContext, id| caret(&view, cx, Position::new(id, 10));
    let (left, width) = (start(cx, ids[0]).x, end(cx, ids[0]).x - start(cx, ids[0]).x);
    align(&view, ids[1], CENTER, cx);
    align(&view, ids[2], END, cx);

    // The same text, drawn as wide, further right; the centred rows
    // halfway between the start and end ones.
    let (centred, ended) = (start(cx, ids[1]).x, start(cx, ids[2]).x);
    assert!(centred > left + px(20.), "centred text starts right of the edge");
    assert!(ended > centred + px(20.), "end text starts right of centred text");
    assert!(close(end(cx, ids[1]).x - centred, width), "centred text is as wide");
    assert!(close(end(cx, ids[2]).x - ended, width), "end text is as wide");
    assert!(close(centred - left, ended - centred), "centred is halfway");
    assert!(close(start(cx, ids[0]).x, left), "start text did not move");

    // A click lands on the offset whose caret it is at, in either.
    for id in [ids[1], ids[2]] {
        for offset in [0, 6, 10] {
            // Just left of the caret: end text ends at the window's edge.
            let at = caret(&view, cx, Position::new(id, offset));
            click(cx, at + point(px(-0.5), px(6.)));
            assert_eq!(selection(&view, cx), Selection::caret(id, offset), "offset {offset}");
        }
    }
    // Left of centred text is its start; right of it, its end.
    let at = point(left + px(4.), start(cx, ids[1]).y + px(6.));
    click(cx, at);
    assert_eq!(selection(&view, cx), Selection::caret(ids[1], 0));
    let at = end(cx, ids[1]) + point(px(12.), px(6.));
    click(cx, at);
    assert_eq!(selection(&view, cx), Selection::caret(ids[1], 10));
}

#[ui::test]
fn justified_rows_fill_the_width_and_clicks_follow_them(cx: &mut ui::TestAppContext) {
    let words = "wrap me ".repeat(200);
    let text = words.trim_end();
    let (view, cx) = open(cx, &format!("{text}\n\n{text}\n"));
    let ids = blocks(&view, cx);
    let row_end = |cx: &mut VisualTestContext, id: BlockId| {
        // The last offset still on the first row, and where it is.
        let top = caret(&view, cx, Position::new(id, 0)).y;
        let mut last = 0;
        for offset in 1..text.len() {
            if caret(&view, cx, Position::new(id, offset)).y > top {
                break;
            }
            last = offset;
        }
        (last, caret(&view, cx, Position::new(id, last)))
    };
    let (plain_wrap, plain_end) = row_end(cx, ids[0]);
    align(&view, ids[1], JUSTIFY, cx);
    let (wrap, justified_end) = row_end(cx, ids[1]);
    assert_eq!(wrap, plain_wrap, "justifying moves no word to another row");
    let starts =
        (caret(&view, cx, Position::new(ids[0], 0)), caret(&view, cx, Position::new(ids[1], 0)));
    assert!(close(starts.0.x, starts.1.x), "the first row still begins at the start");
    assert!(justified_end.x > plain_end.x + px(1.), "the row's spaces were widened");

    // A word inside the stretched row: its carets moved right, and a
    // click on one finds it.
    let word = text[..wrap].rfind(" me").expect("a word on the first row") + 1;
    let (plain, stretched) = (
        caret(&view, cx, Position::new(ids[0], word)),
        caret(&view, cx, Position::new(ids[1], word)),
    );
    assert!(stretched.x > plain.x, "words after widened spaces move right");
    click(cx, stretched + point(px(0.5), px(6.)));
    assert_eq!(selection(&view, cx), Selection::caret(ids[1], word));

    // The last row is not stretched: it ends where unjustified text does.
    let ends = (
        caret(&view, cx, Position::new(ids[0], text.len())),
        caret(&view, cx, Position::new(ids[1], text.len())),
    );
    assert!(ends.1.y > justified_end.y, "the text wraps onto more rows");
    assert!(close(ends.0.x, ends.1.x), "the last row sits at the start edge");
}
