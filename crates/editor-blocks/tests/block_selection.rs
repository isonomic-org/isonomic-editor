// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Block selections: Escape lifts text to its blocks, and the arrows
//! move or grow a block selection.

mod common;

use common::Session;
use editor_commands as cmd;
use editor_model::*;

/// Four paragraphs, the third nested in the second.
fn four() -> (Session, [BlockId; 4]) {
    let mut s = Session::new(1);
    for (at, text) in ["one", "two", "three", "four"].into_iter().enumerate() {
        if at > 0 {
            s.enter();
        }
        s.type_text(text);
    }
    let ids = [s.block(0), s.block(1), s.block(2), s.block(3)];
    s.selection = Selection::caret(ids[2], 0);
    assert!(s.tab());
    (s, ids)
}

#[test]
fn escape_lifts_a_text_selection_to_its_blocks() {
    let (s, [a, b, c, _]) = four();
    let doc = s.doc();
    let caret = Selection::caret(a, 1);
    assert_eq!(cmd::lift_selection(&doc, &caret), Some(Selection::Blocks(vec![a])));
    // Across a parent and its child, only the parent: the child goes
    // with it.
    let across = Selection::Text { anchor: Position::new(a, 1), head: Position::new(c, 2) };
    assert_eq!(cmd::lift_selection(&doc, &across), Some(Selection::Blocks(vec![a, b])));
    assert_eq!(cmd::lift_selection(&doc, &Selection::Blocks(vec![a])), None);
}

#[test]
fn the_arrows_move_and_grow_a_block_selection() {
    let (s, [a, b, c, d]) = four();
    let doc = s.doc();
    let order = doc.flat();
    let step = |selection: &Selection, down: bool, extend: bool| {
        cmd::step_blocks(&doc, &order, selection, down, extend)
    };
    let just = |id| Selection::Blocks(vec![id]);
    assert_eq!(step(&just(a), true, false), Some(just(b)));
    // From a block with a child, Down goes past the child, which is
    // selected with it already.
    assert_eq!(step(&just(b), true, false), Some(just(d)));
    assert_eq!(step(&just(c), true, false), Some(just(d)));
    assert_eq!(step(&just(d), false, false), Some(just(c)));
    assert_eq!(step(&just(d), true, false), None, "the document's end");
    assert_eq!(step(&just(a), false, false), None, "and its start");

    // Shift grows it, in document order.
    let grown = step(&just(a), true, true).unwrap();
    assert_eq!(grown, Selection::Blocks(vec![a, b]));
    assert_eq!(step(&grown, true, true), Some(Selection::Blocks(vec![a, b, d])));
    assert_eq!(step(&just(d), false, true), Some(Selection::Blocks(vec![c, d])));

    // Hidden blocks are not in the order and are stepped over.
    let shown: Vec<BlockId> = order.iter().copied().filter(|id| *id != c).collect();
    assert_eq!(cmd::step_blocks(&doc, &shown, &just(d), false, false), Some(just(b)));
    assert_eq!(step(&Selection::caret(a, 0), true, false), None, "text is not stepped");
}
