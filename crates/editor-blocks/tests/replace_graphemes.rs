// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Replacing every match where a replacement joins with what is next to
//! it: matches that touch, combining marks, emoji and CJK text.

mod common;

use common::{Session, sync};
use editor_commands as cmd;
use editor_model::*;

fn one(text: &str) -> Session {
    let mut s = Session::new(1);
    let doc = s.doc();
    s.run(cmd::insert_text(&doc, &s.selection, text, None));
    s
}

/// Replaces every match of `query` and checks the result, the caret,
/// and that one undo brings the text back and one redo redoes it.
fn replace_all(text: &str, query: &str, with: &str) -> String {
    let mut s = one(text);
    let doc = s.doc();
    let matches = cmd::find_text(&doc, query);
    assert!(!matches.is_empty(), "{text:?} has {query:?}");
    assert!(s.run(cmd::replace_matches(&doc, &matches, with)), "{text:?} {query:?} {with:?}");
    let after = s.text(0);
    let head = s.selection.head().unwrap();
    assert!(is_grapheme_boundary(&after, head.offset), "{after:?} caret {}", head.offset);
    assert!(s.store.anchor(head).is_some());
    assert!(s.undo());
    assert_eq!(s.text(0), text);
    assert!(s.redo());
    assert_eq!(s.text(0), after);
    after
}

#[test]
fn matches_that_touch_take_a_combining_mark() {
    assert_eq!(replace_all("aa", "a", "\u{301}"), "\u{301}\u{301}");
    assert_eq!(replace_all("aaa", "a", "e\u{301}"), "e\u{301}e\u{301}e\u{301}");
    assert_eq!(replace_all("xaax", "a", "\u{308}"), "x\u{308}\u{308}x");
    // The replacement joins with the text before it.
    assert_eq!(replace_all("eXeX", "x", "\u{301}"), "e\u{301}e\u{301}");
}

#[test]
fn matches_that_touch_take_emoji_that_join() {
    let zwj = "\u{1f468}\u{200d}";
    assert_eq!(replace_all("xx", "x", zwj), format!("{zwj}{zwj}"));
    assert_eq!(replace_all("xx\u{1f469}", "x", zwj), format!("{zwj}{zwj}\u{1f469}"));
    // Two regional indicators make a flag across the two replacements.
    assert_eq!(replace_all("xxxx", "x", "\u{1f1eb}"), "\u{1f1eb}".repeat(4));
    assert_eq!(
        replace_all("\u{1f1eb}\u{1f1f7}\u{1f1eb}\u{1f1f7}", "\u{1f1eb}\u{1f1f7}", "ok"),
        "okok"
    );
    assert_eq!(replace_all("👍🏽👍🏽", "👍🏽", "\u{200d}"), "\u{200d}\u{200d}");
}

#[test]
fn cjk_matches_are_replaced_side_by_side() {
    assert_eq!(replace_all("漢字字漢", "字", "子"), "漢子子漢");
    assert_eq!(replace_all("字字字", "字", ""), "");
    assert_eq!(replace_all("日本語の日本語", "日本", "にほん"), "にほん語のにほん語");
    assert_eq!(replace_all("한국한국", "한국", "\u{1100}"), "\u{1100}\u{1100}");
}

#[test]
fn every_pairing_of_text_and_replacement_applies() {
    let texts = ["aa", "a a", "aaa", "ae\u{301}a", "字a字", "👩a👩a", "🇫🇷a🇫🇷", "a\u{200d}a"];
    let withs =
        ["", "\u{301}", "\u{200d}", "\u{1f468}\u{200d}", "\u{1f1eb}", "字", "\u{1160}", "a"];
    for text in texts {
        for with in withs {
            let expected = cmd::find_text(&one(text).doc(), "a").iter().rev().fold(
                text.to_owned(),
                |mut out, (_, range)| {
                    out.replace_range(range.clone(), with);
                    out
                },
            );
            assert_eq!(replace_all(text, "a", with), expected, "{text:?} {with:?}");
        }
    }
}

#[test]
fn matches_that_touch_keep_their_own_marks() {
    let mut s = one("xxx");
    let id = s.block(0);
    let doc = s.doc();
    assert!(s.run(cmd::toggle_mark(&doc, &Selection::range(id, 1, 2), MarkKind::Bold, None)));
    let doc = s.doc();
    let matches = cmd::find_text(&doc, "x");
    assert!(s.run(cmd::replace_matches(&doc, &matches, "\u{301}y")));
    assert_eq!(s.markdown(), "\u{301}y**\u{301}y**\u{301}y\n");
    assert_eq!(s.selection, Selection::caret(id, 9));
}

#[test]
fn a_remote_edit_between_matches_that_touch_survives() {
    // A replacement that joins nothing stays one op per match; one that
    // joins the next takes both matches in one op. Either way the remote
    // letter is kept, and undo gives back both matches next to it.
    for with in ["x", "\u{301}"] {
        let mut a = one("aa");
        let mut b = Session::join(&a, 2);
        let doc = a.doc();
        let matches = cmd::find_text(&doc, "a");
        assert!(a.run(cmd::replace_matches(&doc, &matches, with)));
        let id = b.block(0);
        b.selection = Selection::caret(id, 1);
        b.type_text("b");
        sync(&mut a, &mut b);
        assert_eq!(a.text(0), b.text(0));
        assert!(a.text(0).contains('b'), "{:?}", a.text(0));
        assert!(a.undo());
        sync(&mut a, &mut b);
        assert_eq!((a.text(0), b.text(0)), ("aab".into(), "aab".into()), "{with:?}");
    }
}
