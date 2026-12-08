// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Replacing what was found, and pasting text as it is.

mod common;

use std::sync::Arc;

use common::Session;
use editor_blocks::standard_registry;
use editor_commands as cmd;
use editor_formats::from_plain_text;
use editor_model::*;

fn registry() -> Arc<Registry> {
    Arc::new(standard_registry())
}

fn session(text: &[&str]) -> Session {
    let mut s = Session::new(1);
    for (at, line) in text.iter().enumerate() {
        if at > 0 {
            s.enter();
        }
        s.type_text(line);
    }
    s
}

#[test]
fn replacing_every_match_is_one_undo_step() {
    let mut s = session(&["the cat and the dog", "then the end"]);
    let doc = s.doc();
    let matches = cmd::find_text(&doc, "the");
    assert_eq!(matches.len(), 4);
    assert!(s.run(cmd::replace_matches(&doc, &matches, "a")));
    assert_eq!(s.markdown(), "a cat and a dog\n\nan a end\n");
    // The caret ends after the last replacement, in its block's new text.
    assert_eq!(s.selection, Selection::caret(s.block(1), 4));
    assert!(s.undo());
    assert_eq!(s.markdown(), "the cat and the dog\n\nthen the end\n");
}

#[test]
fn a_replacement_keeps_the_marks_of_what_it_replaces() {
    let mut s = session(&["say hello now"]);
    let id = s.block(0);
    let doc = s.doc();
    assert!(s.run(cmd::toggle_mark(&doc, &Selection::range(id, 4, 9), MarkKind::Bold, None)));
    let doc = s.doc();
    let matches = cmd::find_text(&doc, "HELLO");
    assert!(s.run(cmd::replace_matches(&doc, &matches, "goodbye")));
    assert_eq!(s.markdown(), "say **goodbye** now\n");
}

#[test]
fn a_longer_replacement_that_holds_the_query_does_not_loop() {
    let mut s = session(&["ab ab ab"]);
    let doc = s.doc();
    let matches = cmd::find_text(&doc, "ab");
    assert!(s.run(cmd::replace_matches(&doc, &matches, "abab")));
    assert_eq!(s.text(0), "abab abab abab");
    assert_eq!(s.selection, Selection::caret(s.block(0), 14));
}

#[test]
fn replacing_with_nothing_deletes_and_code_stays_plain() {
    let mut s = session(&["x = 1; x = 2;"]);
    let id = s.block(0);
    let doc = s.doc();
    let props = Props::new();
    assert!(s.run(cmd::convert_block(&doc, &Selection::caret(id, 0), kinds::CODE, &props)));
    let doc = s.doc();
    let matches = cmd::find_text(&doc, " ");
    assert!(s.run(cmd::replace_matches(&doc, &matches, "")));
    assert_eq!(s.text(0), "x=1;x=2;");
    assert!(matches!(s.doc().get(id).unwrap().content, Content::Plain(_)));
}

#[test]
fn stale_or_broken_matches_are_skipped_not_a_panic() {
    let mut s = session(&["héllo", "tail"]);
    let (first, second) = (s.block(0), s.block(1));
    let doc = s.doc();
    let gone = BlockId(0xdead);
    let matches = vec![
        (gone, 0..1),   // no such block
        (first, 1..2),  // inside a character
        (first, 0..99), // past the end
        (first, 3..3),  // empty
        (second, 0..2), // fine
        (second, 1..3), // overlaps the one before
    ];
    assert!(s.run(cmd::replace_matches(&doc, &matches, "T")));
    assert_eq!((s.text(0), s.text(1)), ("héllo".into(), "Til".into()));
    assert_eq!(cmd::replace_matches(&s.doc(), &[(first, 1..2)], "z"), None);
    assert_eq!(cmd::replace_matches(&s.doc(), &[], "z"), None);
}

#[test]
fn plain_text_pastes_as_it_is() {
    let mut s = session(&["start  end"]);
    let id = s.block(0);
    s.selection = Selection::caret(id, 6);
    // One line goes in as text, with no Markdown read from it.
    let line = from_plain_text("**not bold** ", registry(), &mut SeqIds::new(50));
    let doc = s.doc();
    let tx = cmd::insert_fragment(&doc, &s.selection, &line, s.store.ids());
    assert!(s.run(tx));
    assert_eq!(s.text(0), "start **not bold**  end");
    let doc = s.doc();
    let Content::Inline(text) = &doc.get(id).unwrap().content else { panic!("text") };
    assert!(text.runs().iter().all(|run| run.marks.is_plain()));

    // More lines go in as paragraphs, whatever they start with.
    let lines = from_plain_text("# one\r\n- two\n", registry(), &mut SeqIds::new(60));
    let doc = s.doc();
    let tx = cmd::insert_fragment(&doc, &s.selection, &lines, s.store.ids());
    assert!(s.run(tx));
    let doc = s.doc();
    let kinds: Vec<_> = doc.flat().iter().map(|id| doc.get(*id).unwrap().kind.clone()).collect();
    assert!(kinds.iter().all(|kind| kind.is(kinds::PARAGRAPH)), "{kinds:?}");
    assert_eq!((s.text(1), s.text(2)), ("# one".into(), "- two".into()));
    assert!(s.undo());
    assert_eq!(s.doc().flat().len(), 1);
}

#[test]
fn plain_text_drops_atom_placeholders() {
    let text = format!("a{ATOM_CHAR}b");
    let doc = from_plain_text(&text, registry(), &mut SeqIds::new(1));
    let only = doc.get(doc.root()[0]).unwrap();
    assert_eq!(only.content.text(), "ab");
    assert!(from_plain_text("", registry(), &mut SeqIds::new(1)).root().is_empty());
}

#[test]
fn replaceable_matches_are_the_ones_replaced() {
    let s = session(&["the cat and the dog", "abc"]);
    let doc = s.doc();
    let (first, second) = (s.block(0), s.block(1));
    let matches = vec![
        (first, 12..15),
        (second, 0..9), // past the text
        (first, 0..3),
        (first, 1..4),  // overlaps the one before
        (second, 1..1), // empty
        (first, 16..19),
    ];
    let kept = cmd::replaceable_matches(&doc, &matches);
    assert_eq!(kept, vec![(first, vec![0..3, 12..15, 16..19])]);
    let mut s = s;
    assert!(s.run(cmd::replace_matches(&doc, &matches, "X")));
    assert_eq!(s.markdown(), "X cat and X X\n\nabc\n");
}

fn one(text: &str) -> Session {
    let mut s = Session::new(1);
    let doc = s.doc();
    s.run(cmd::insert_text(&doc, &s.selection, text, None));
    s
}

#[test]
fn the_caret_after_a_replacement_is_past_a_grapheme_it_joins() {
    // A joiner joins the replacement to the person after it; a regional
    // indicator joins it to the one after it into a flag.
    for (text, with) in [("x👩", "👨\u{200d}"), ("x🇷", "🇫")] {
        let mut s = one(text);
        let doc = s.doc();
        let matches = cmd::find_text(&doc, "x");
        assert!(s.run(cmd::replace_matches(&doc, &matches, with)));
        let text = s.text(0);
        assert_eq!(s.selection, Selection::caret(s.block(0), text.len()), "{text:?}");
        assert!(s.store.anchor(s.selection.head().unwrap()).is_some());
    }
}

#[test]
fn the_caret_after_a_replacement_in_code_counts_no_atoms() {
    let mut s = one("x = x");
    let id = s.block(0);
    let doc = s.doc();
    assert!(s.run(cmd::convert_block(&doc, &s.selection.clone(), kinds::CODE, &Props::new())));
    let doc = s.doc();
    let matches = cmd::find_text(&doc, "x");
    let with = format!("{ATOM_CHAR}y");
    assert!(s.run(cmd::replace_matches(&doc, &matches, &with)));
    assert_eq!(s.text(0), "y = y");
    assert_eq!(s.selection, Selection::caret(id, 5));
    s.type_text("!");
    assert_eq!(s.text(0), "y = y!", "typing goes on where the caret is");
}
