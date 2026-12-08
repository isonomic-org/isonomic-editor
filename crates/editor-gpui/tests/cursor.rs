// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The cursor over the text: the I-beam, and the pointing hand where a
//! press ticks a to-do.

extern crate ui as gpui;

mod common;

use common::{blocks, open, settle};
use editor_model::Position;
use ui::{
    CursorStyle, MouseMoveEvent, Pixels, Point, TestAppContext, VisualTestContext, point, px,
};

fn hover(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_event(MouseMoveEvent { position: at, ..Default::default() });
    settle(cx);
}

#[ui::test]
fn text_shows_the_i_beam_and_a_to_do_box_the_hand(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "alpha\n\n- [ ] buy milk\n");
    let ids = blocks(&view, cx);
    let cursor = |cx: &mut VisualTestContext| view.read_with(cx, |view, _| view.pointer_cursor());
    assert_eq!(cursor(cx), CursorStyle::IBeam, "at rest, the text cursor");

    let text = view.read_with(cx, |view, _| view.caret_point(Position::new(ids[1], 0))).unwrap();
    hover(cx, text + point(px(-14.), px(8.)));
    assert_eq!(cursor(cx), CursorStyle::PointingHand, "over the to-do's box");
    hover(cx, text + point(px(10.), px(8.)));
    assert_eq!(cursor(cx), CursorStyle::IBeam, "over its text");

    let first = view.read_with(cx, |view, _| view.caret_point(Position::new(ids[0], 0))).unwrap();
    hover(cx, first + point(px(-14.), px(8.)));
    assert_eq!(cursor(cx), CursorStyle::IBeam, "beside a paragraph, which has no box");
}

#[ui::test]
fn a_combining_mark_from_outside_moves_the_caret_off_its_grapheme(cx: &mut TestAppContext) {
    use editor_model::{InlineText, Intent, Op, Selection, Transaction};
    let (view, cx) = open(cx, "cafe\n");
    let ids = blocks(&view, cx);
    let state = view.read_with(cx, |view, _| view.state().clone());
    state.update(cx, |s, cx| s.select(Selection::caret(ids[0], 4), cx));
    // An accent arrives right after the caret's letter, as a remote
    // replica might send; then the caret is between the letter and it.
    state.update(cx, |s, cx| {
        let accent =
            Op::ReplaceText { id: ids[0], range: 4..4, with: InlineText::plain("\u{301}") };
        let _ = s.store_mut().apply(&Transaction::new(Intent::Command).op(accent), None);
        s.select(Selection::caret(ids[0], 4), cx);
        s.refresh(cx);
    });
    settle(cx);
    assert_eq!(state.read_with(cx, |s, _| s.selection().clone()), Selection::caret(ids[0], 3));
    // Typing there goes before the whole letter, and is not lost.
    state.update(cx, |s, cx| s.insert_text("x", cx));
    assert_eq!(state.read_with(cx, |s, _| s.markdown()), "cafxe\u{301}\n");
}

#[ui::test]
fn a_selection_whose_ends_land_inside_graphemes_after_an_import_moves_off_them(
    cx: &mut TestAppContext,
) {
    use editor_model::{InlineText, Intent, Op, Selection, Transaction};
    use editor_store::Store;
    let (view, cx) = open(cx, "ab\n\ncd\n");
    let ids = blocks(&view, cx);
    let state = view.read_with(cx, |view, _| view.state().clone());
    let at = Position::new;
    let range = Selection::Text { anchor: at(ids[0], 1), head: at(ids[1], 1) };
    state.update(cx, |s, cx| s.select(range, cx));
    // Another replica adds an accent after the first letter of each
    // block; the import puts both ends of the selection inside one.
    state.update(cx, |s, cx| {
        let bytes = s.store_mut().export_snapshot().unwrap();
        let mut other = Store::open(s.snapshot().registry().clone(), 9, &bytes).unwrap();
        let version = other.version();
        let accent = |id| Op::ReplaceText { id, range: 1..1, with: InlineText::plain("\u{301}") };
        let tx = Transaction::new(Intent::Command).op(accent(ids[0])).op(accent(ids[1]));
        other.apply(&tx, None).unwrap();
        let update = other.export_since(&version).unwrap();
        s.store_mut().import(&update).unwrap();
        s.refresh(cx);
    });
    settle(cx);
    let expected = Selection::Text { anchor: at(ids[0], 0), head: at(ids[1], 0) };
    assert_eq!(state.read_with(cx, |s, _| s.selection().clone()), expected);
    assert_eq!(state.read_with(cx, |s, _| s.markdown()), "a\u{301}b\n\nc\u{301}d\n");
}
