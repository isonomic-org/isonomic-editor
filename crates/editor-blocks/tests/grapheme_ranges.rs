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

/// "👩👨" with a joiner typed between them: the caret is left inside
/// the joined grapheme, at byte 7.
fn joined() -> Session {
    let mut s = one("\u{1f469}\u{1f468}");
    s.selection = Selection::caret(s.block(0), 4);
    let doc = s.doc();
    assert!(s.run(cmd::insert_text(&doc, &s.selection, "\u{200d}", None)));
    assert_eq!(s.selection, Selection::caret(s.block(0), 7));
    s
}

#[test]
fn backspace_and_delete_work_from_a_caret_inside_a_grapheme() {
    let mut s = joined();
    assert!(s.backspace());
    assert_eq!(s.text(0), "\u{1f468}");
    let mut s = joined();
    assert!(s.delete());
    assert_eq!(s.text(0), "\u{1f469}\u{200d}");
}

#[test]
fn a_paste_goes_in_at_a_caret_inside_a_grapheme() {
    let mut s = joined();
    let fragment = editor_formats::from_plain_text(
        "x",
        std::sync::Arc::new(editor_blocks::standard_registry()),
        &mut SeqIds::new(50),
    );
    let doc = s.doc();
    let tx = cmd::insert_fragment(&doc, &s.selection, &fragment, s.store.ids());
    assert!(s.run(tx));
    assert!(s.text(0).contains('x'));
}

#[test]
fn a_mark_on_a_selection_ending_inside_a_grapheme_takes_the_whole_grapheme() {
    let mut s = joined();
    select(&mut s, 0..7);
    let doc = s.doc();
    assert!(s.run(cmd::toggle_mark(&doc, &s.selection, MarkKind::Bold, None)));
    let doc = s.doc();
    let Some(Content::Inline(text)) = doc.get(s.block(0)).map(|b| b.content.clone()) else {
        panic!("not inline text")
    };
    assert!(text.range_has(0..text.len(), MarkKind::Bold));
}

#[test]
fn a_link_is_removed_from_a_selection_ending_inside_a_grapheme() {
    let mut s = joined();
    let len = s.text(0).len();
    select(&mut s, 0..len);
    let doc = s.doc();
    assert!(s.run(cmd::set_link(&doc, &s.selection, Some("https://a.test"))));
    select(&mut s, 0..7);
    let doc = s.doc();
    assert!(s.run(cmd::set_link(&doc, &s.selection, None)));
    let doc = s.doc();
    let Some(Content::Inline(text)) = doc.get(s.block(0)).map(|b| b.content.clone()) else {
        panic!("not inline text")
    };
    assert!(!text.range_has(0..text.len(), MarkKind::Link));
}
