// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Commands given a selection whose ends fall inside a grapheme, as an
//! input method can name one: the text comes out as if the selected
//! part alone were replaced, and every operation they make has its
//! ends on grapheme boundaries, which the store requires.

mod common;

use common::Session;
use editor_commands as cmd;
use editor_model::*;

fn one(text: &str) -> Session {
    let mut s = Session::new(1);
    let doc = s.doc();
    s.run(cmd::insert_text(&doc, &s.selection, text, None));
    s
}

fn select(s: &mut Session, range: std::ops::Range<usize>) {
    s.selection = Selection::range(s.block(0), range.start, range.end);
}

#[test]
fn typing_over_part_of_a_grapheme_replaces_that_part() {
    // The accent after "e" is selected alone and replaced.
    let mut s = one("e\u{301}x");
    select(&mut s, 1..3);
    let doc = s.doc();
    assert!(s.run(cmd::insert_text(&doc, &s.selection, "\u{300}", None)));
    assert_eq!(s.text(0), "e\u{300}x");
    assert_eq!(s.selection, Selection::caret(s.block(0), 3));
    assert!(s.undo());
    assert_eq!(s.text(0), "e\u{301}x");
}

#[test]
fn a_caret_inside_a_grapheme_puts_text_in_where_it_is() {
    // Between the second person and the joiner after it.
    let family = "👩\u{200d}👩\u{200d}👧";
    let mut s = one(family);
    s.selection = Selection::caret(s.block(0), 4);
    let doc = s.doc();
    assert!(s.run(cmd::insert_text(&doc, &s.selection, "a", None)));
    assert_eq!(s.text(0), format!("{}a{}", &family[..4], &family[4..]));
    assert_eq!(s.selection, Selection::caret(s.block(0), 5));
}

#[test]
fn the_rest_of_a_grapheme_keeps_its_marks() {
    let mut s = one("e\u{301}a");
    let id = s.block(0);
    let bold = Op::AddMark { id, range: 0..3, mark: Mark::Bold };
    assert!(s.run(Some(Transaction::new(Intent::Command).op(bold))));
    select(&mut s, 1..3);
    let doc = s.doc();
    let plain = Some(Marks::default());
    assert!(s.run(cmd::insert_text(&doc, &s.selection, "\u{302}", plain)));
    let inline = s.doc().get(id).unwrap().content.to_inline();
    assert_eq!(inline.text(), "e\u{302}a");
    let bold = Marks::default().with(Mark::Bold);
    let runs: Vec<_> = inline.runs().iter().map(|run| (run.len, run.marks.clone())).collect();
    assert_eq!(runs, [(1, bold), (3, Marks::default())], "the letter stays bold");
}

#[test]
fn enter_inside_a_grapheme_splits_after_it() {
    let mut s = one("e\u{301}x");
    s.selection = Selection::caret(s.block(0), 1);
    assert!(s.enter());
    assert_eq!((s.text(0), s.text(1)), ("e\u{301}".to_owned(), "x".to_owned()));
}

#[test]
fn deleting_part_of_a_grapheme_deletes_that_part() {
    let mut s = one("e\u{301}x");
    select(&mut s, 1..3);
    let doc = s.doc();
    assert!(s.run(cmd::delete_selection(&doc, &s.selection)));
    assert_eq!(s.text(0), "ex");
}

#[test]
fn a_selection_across_blocks_from_inside_a_grapheme_keeps_the_part_before() {
    let mut s = one("e\u{301}");
    s.enter();
    s.type_text("xy");
    s.selection = Selection::Text {
        anchor: Position::new(s.block(0), 1),
        head: Position::new(s.block(1), 1),
    };
    let doc = s.doc();
    assert!(s.run(cmd::insert_text(&doc, &s.selection, "o", None)));
    assert_eq!(s.text(0), "eoy");
}
