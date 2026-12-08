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
