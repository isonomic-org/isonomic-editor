// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where pasted blocks go: before the block when the caret is at the
//! start of its text, after it when the caret is further on, and in
//! place of an empty paragraph.

mod common;

use std::sync::Arc;

use common::Session;
use editor_blocks::standard_registry;
use editor_commands as cmd;
use editor_formats::from_markdown;
use editor_model::*;

/// A session holding `a`, `b`, `c` as three paragraphs.
fn three() -> Session {
    let mut s = Session::new(1);
    s.type_text("a");
    s.enter();
    s.type_text("b");
    s.enter();
    s.type_text("c");
    assert_eq!(s.markdown(), "a\n\nb\n\nc\n");
    s
}

fn paste(s: &mut Session, markdown: &str) {
    let fragment = from_markdown(markdown, Arc::new(standard_registry()), &mut SeqIds::new(900));
    let doc = s.doc();
    let tx = cmd::insert_fragment(&doc, &s.selection, &fragment, s.store.ids());
    assert!(s.run(tx), "{markdown:?} did not paste");
}

#[test]
fn cut_blocks_pasted_at_the_start_of_the_next_go_back_in_place() {
    let mut s = three();
    s.selection = Selection::Blocks(vec![s.block(0), s.block(1)]);
    let doc = s.doc();
    let fragment = cmd::copy_fragment(&doc, &s.selection).unwrap();
    assert!(s.run(cmd::delete_selection(&doc, &s.selection)));
    assert_eq!(s.markdown(), "c\n");
    // The view puts the caret at the start of the block that follows.
    s.selection = Selection::caret(s.block(0), 0);
    let doc = s.doc();
    let tx = cmd::insert_fragment(&doc, &s.selection, &fragment, s.store.ids());
    assert!(s.run(tx));
    assert_eq!(s.markdown(), "a\n\nb\n\nc\n");
    // The caret ends after what was pasted.
    assert_eq!(s.selection, Selection::caret(s.block(1), 1));
    assert!(s.undo());
    assert_eq!(s.markdown(), "c\n");
}

#[test]
fn blocks_pasted_at_the_start_of_a_block_go_before_it() {
    let mut s = three();
    s.selection = Selection::caret(s.block(1), 0);
    let kept = s.block(1);
    paste(&mut s, "x\n\ny\n");
    assert_eq!(s.markdown(), "a\n\nx\n\ny\n\nb\n\nc\n");
    assert_eq!(s.block(3), kept, "the block the caret was in keeps its ID");
    assert_eq!(s.selection, Selection::caret(s.block(2), 1));
}

#[test]
fn blocks_pasted_in_the_middle_or_at_the_end_go_after_it() {
    let mut s = Session::new(1);
    s.type_text("one");
    s.selection = Selection::caret(s.block(0), 1);
    paste(&mut s, "x\n\ny\n");
    assert_eq!(s.markdown(), "one\n\nx\n\ny\n");
    s.selection = Selection::caret(s.block(2), 1);
    paste(&mut s, "z\n\nw\n");
    assert_eq!(s.markdown(), "one\n\nx\n\ny\n\nz\n\nw\n");
}

#[test]
fn blocks_pasted_into_an_empty_paragraph_take_its_place() {
    let mut s = three();
    s.selection = Selection::caret(s.block(2), 1);
    s.enter();
    assert_eq!(s.doc().flat().len(), 4);
    paste(&mut s, "x\n\ny\n");
    assert_eq!(s.markdown(), "a\n\nb\n\nc\n\nx\n\ny\n");
}

#[test]
fn a_selection_from_the_start_of_a_block_is_replaced_by_blocks_in_place() {
    let mut s = three();
    let b = s.block(1);
    s.selection = Selection::range(b, 0, 1);
    paste(&mut s, "x\n\ny\n");
    // The selected text is gone; the block left empty is replaced.
    assert_eq!(s.markdown(), "a\n\nx\n\ny\n\nc\n");
}
