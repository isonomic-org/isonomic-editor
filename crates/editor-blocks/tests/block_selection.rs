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
        cmd::step_blocks(&doc, &order, selection, None, down, extend).map(|(s, _)| s)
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
    let stepped = cmd::step_blocks(&doc, &shown, &just(d), None, false, false);
    assert_eq!(stepped.map(|(s, _)| s), Some(just(b)));
    assert_eq!(step(&Selection::caret(a, 0), true, false), None, "text is not stepped");
}

/// Steps `selection` with the range kept from the step before, as the
/// view does, and gives the selection.
fn walk(
    doc: &Document,
    order: &[BlockId],
    from: Selection,
    steps: &[(bool, bool)],
) -> Vec<Selection> {
    let (mut selection, mut range) = (from, None);
    let mut seen = Vec::new();
    for (down, extend) in steps {
        if let Some((next, kept)) = cmd::step_blocks(doc, order, &selection, range, *down, *extend)
        {
            (selection, range) = (next, Some(kept));
        }
        seen.push(selection.clone());
    }
    seen
}

#[test]
fn shift_back_towards_the_anchor_shrinks_the_selection() {
    let (s, [a, b, c, d]) = four();
    let doc = s.doc();
    let order = doc.flat();
    let blocks = |ids: &[BlockId]| Selection::Blocks(ids.to_vec());
    // Down, down, then up and up again: it grows to the end, comes back
    // to where it started, and grows the other way.
    let (down, up) = ((true, true), (false, true));
    let seen = walk(&doc, &order, blocks(&[a]), &[down, down, up, up]);
    assert_eq!(seen, [blocks(&[a, b]), blocks(&[a, b, d]), blocks(&[a, b]), blocks(&[a])]);

    // Up from the last block, then back down: the anchor stays at d.
    let seen = walk(&doc, &order, blocks(&[d]), &[up, up, down, down, down]);
    let expected = [blocks(&[c, d]), blocks(&[b, d]), blocks(&[c, d]), blocks(&[d]), blocks(&[d])];
    assert_eq!(seen, expected, "and stops at the document's end");

    // Past the anchor it grows on the other side.
    let seen = walk(&doc, &order, blocks(&[b]), &[down, up, up]);
    assert_eq!(seen, [blocks(&[b, d]), blocks(&[b]), blocks(&[a, b])]);

    // A range that no longer gives the selection is not used.
    let stale = cmd::BlockRange { anchor: a, head: d };
    let stepped = cmd::step_blocks(&doc, &order, &blocks(&[d]), Some(stale), false, true);
    assert_eq!(stepped.map(|(s, _)| s), Some(blocks(&[c, d])));
}

#[test]
fn a_hidden_first_block_steps_from_the_first_one_drawn() {
    let (s, [_, b, c, d]) = four();
    let doc = s.doc();
    // c is hidden, and selected with d.
    let shown: Vec<BlockId> = doc.flat().into_iter().filter(|id| *id != c).collect();
    let both = Selection::Blocks(vec![c, d]);
    let step =
        |down, extend| cmd::step_blocks(&doc, &shown, &both, None, down, extend).map(|(s, _)| s);
    assert_eq!(step(false, false), Some(Selection::Blocks(vec![b])));
    assert_eq!(step(false, true), Some(Selection::Blocks(vec![b, d])), "b holds c");
    assert_eq!(step(true, false), None, "nothing after d");
    // With no selected block drawn there is nothing to step from.
    let hidden = Selection::Blocks(vec![c]);
    assert_eq!(cmd::step_blocks(&doc, &shown, &hidden, None, false, false), None);
}

#[test]
fn moving_a_block_selection_moves_every_block_in_it() {
    let (mut s, [a, b, c, d]) = four();
    s.selection = Selection::caret(d, 4);
    s.enter();
    s.type_text("five");
    let e = s.block(4);
    assert_eq!(s.doc().root(), [a, b, d, e]);

    // Two blocks go up together and keep their order.
    let both = Selection::Blocks(vec![d, e]);
    let doc = s.doc();
    assert!(s.run(cmd::move_up(&doc, &both)));
    assert_eq!(s.doc().root(), [a, d, e, b]);
    assert_eq!(s.doc().children(Some(b)), [c]);
    assert_eq!(s.selection, both);
    let doc = s.doc();
    assert!(s.run(cmd::move_up(&doc, &both)));
    assert_eq!(s.doc().root(), [d, e, a, b]);
    // At the top neither can move, and they do not swap.
    let doc = s.doc();
    assert!(cmd::move_up(&doc, &both).is_none());

    // Blocks that are not neighbours each move one place.
    let apart = Selection::Blocks(vec![d, a]);
    let doc = s.doc();
    assert!(s.run(cmd::move_down(&doc, &apart)));
    assert_eq!(s.doc().root(), [e, d, b, a]);
    // The last one is held at the end; the other still moves.
    let doc = s.doc();
    assert!(s.run(cmd::move_down(&doc, &apart)));
    assert_eq!(s.doc().root(), [e, b, d, a]);
    let doc = s.doc();
    assert!(cmd::move_down(&doc, &apart).is_none());

    // One undo puts the whole selection back.
    assert!(s.store.undo().is_some());
    assert_eq!(s.doc().root(), [e, d, b, a]);
}
