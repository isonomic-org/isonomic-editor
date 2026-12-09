// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Find and replace at its edges: where matches may start and end,
//! what a replacement does to marks, lengths, limits and other
//! replicas.
// A block with one match is written as a list of one range.
#![allow(clippy::single_range_in_vec_init)]

mod common;

use std::ops::Range;
use std::sync::Arc;

use common::{Session, sync};
use editor_blocks::standard_registry;
use editor_commands as cmd;
use editor_formats::from_markdown;
use editor_model::*;

fn session(text: &[&str]) -> Session {
    let mut s = Session::new(1);
    for (at, line) in text.iter().enumerate() {
        if at > 0 {
            s.enter();
        }
        let doc = s.doc();
        s.run(cmd::insert_text(&doc, &s.selection, line, None));
    }
    s
}

fn document(markdown: &str) -> Document {
    from_markdown(markdown, Arc::new(standard_registry()), &mut SeqIds::new(1))
}

/// The ranges found, block by block in document order.
fn ranges(doc: &Document, query: &str) -> Vec<Vec<Range<usize>>> {
    let found = cmd::find_text(doc, query);
    let mut out: Vec<(BlockId, Vec<Range<usize>>)> = Vec::new();
    for (id, range) in found {
        match out.last_mut() {
            Some((last, ranges)) if *last == id => ranges.push(range),
            _ => out.push((id, vec![range])),
        }
    }
    out.into_iter().map(|(_, ranges)| ranges).collect()
}

fn replace_all(s: &mut Session, query: &str, with: &str) -> bool {
    let doc = s.doc();
    let matches = cmd::find_text(&doc, query);
    s.run(cmd::replace_matches(&doc, &matches, with))
}

#[test]
fn matches_sit_at_the_edges_and_never_overlap() {
    let s = session(&["aaaaa", "ab", "b", ""]);
    let doc = s.doc();
    assert_eq!(ranges(&doc, "aa"), [[0..2, 2..4]]);
    assert_eq!(ranges(&doc, "aaaaa"), [[0..5]]);
    assert!(ranges(&doc, "aaaaaa").is_empty(), "a query longer than the text");
    // A whole block, and the last character of one.
    assert_eq!(ranges(&doc, "B"), [[1..2], [0..1]]);
    // A match never runs from one block into the next.
    assert!(ranges(&doc, "abb").is_empty());
    assert!(ranges(&doc, "ab\nb").is_empty());
}

#[test]
fn a_search_goes_on_after_a_start_that_splits_a_grapheme() {
    let s = session(&["e\u{301}e e\u{301}", "🇫🇷🇩🇪🇷🇩", "👨\u{200d}👩\u{200d}👧 👩"]);
    let doc = s.doc();
    // The first and last "e" carry an accent; only the middle one is alone.
    assert_eq!(ranges(&doc, "e"), [[3..4]]);
    assert_eq!(ranges(&doc, "E\u{301}"), [[0..3, 5..8]]);
    // A lone accent is never a match of its own.
    assert!(ranges(&doc, "\u{301}").is_empty());
    // Two halves of neighbouring flags are not a flag.
    assert_eq!(ranges(&doc, "🇷🇩"), [[16..24]]);
    assert_eq!(ranges(&doc, "🇩🇪"), [[8..16]]);
    // One member of a joined family is not found inside it.
    assert_eq!(ranges(&doc, "👩"), [[19..23]]);
    for (id, range) in cmd::find_text(&doc, "🇫🇷") {
        let text = doc.get(id).unwrap().content.text();
        assert!(text.is_char_boundary(range.start) && text.is_char_boundary(range.end));
    }
}

#[test]
fn case_is_ignored_both_ways_and_in_every_script() {
    let s = session(&["Straße STRASSE ǅ ǆ Ǆ", "ΑΒΓ αβγ", "ＡＢＣ ａｂｃ", "日本語と日本"]);
    let doc = s.doc();
    assert_eq!(ranges(&doc, "ǅ").concat().len(), 3);
    assert_eq!(ranges(&doc, "ǆ").concat().len(), 3);
    assert_eq!(ranges(&doc, "αβγ"), [[0..6, 7..13]]);
    assert_eq!(ranges(&doc, "ΑΒΓ"), [[0..6, 7..13]]);
    assert_eq!(ranges(&doc, "ａＢｃ"), [[0..9, 10..19]]);
    assert_eq!(ranges(&doc, "日本"), [[0..6, 12..18]]);
    assert_eq!(ranges(&doc, "STRASSE"), [[8..15]]);
    assert_eq!(ranges(&doc, "sTRAßE"), [[0..7]]);
}

#[test]
fn matches_come_in_document_order_through_nesting_and_every_text_kind() {
    let doc = document(
        "# x one\n\n- x two\n  - x three\n    - x four\n\n---\n\n> x five\n\n```\nx six\nx seven\n```\n\n- [ ] x eight\n",
    );
    let found = cmd::find_text(&doc, "x");
    let flat = doc.flat();
    let order: Vec<usize> =
        found.iter().map(|(id, _)| flat.iter().position(|at| at == id).unwrap()).collect();
    assert!(order.windows(2).all(|pair| pair[0] <= pair[1]), "{order:?}");
    assert_eq!(found.len(), 9, "one in each block, and one more in \"six\"");
    // A line break inside code can be found.
    assert_eq!(cmd::find_text(&doc, "six\nx").len(), 1);
    // A block with no text holds no match, whatever is asked for.
    assert!(cmd::find_text(&doc, "---").is_empty());
}

#[test]
fn a_match_across_marks_takes_the_marks_of_its_first_character() {
    let mut s = Session::new(1);
    let doc = s.doc();
    s.run(cmd::insert_text(&doc, &s.selection, "say hello now hello", None));
    let id = s.block(0);
    let doc = s.doc();
    // "hel" is bold in the first word, "lo" in the second.
    assert!(s.run(cmd::toggle_mark(&doc, &Selection::range(id, 4, 7), MarkKind::Bold, None)));
    let doc = s.doc();
    assert!(s.run(cmd::toggle_mark(&doc, &Selection::range(id, 17, 19), MarkKind::Bold, None)));
    assert_eq!(s.markdown(), "say **hel**lo now hel**lo**\n");
    assert_eq!(ranges(&s.doc(), "HELLO"), [[4..9, 14..19]]);
    assert!(replace_all(&mut s, "hello", "bye"));
    assert_eq!(s.markdown(), "say **bye** now bye\n");
    assert_eq!(s.selection, Selection::caret(id, 15));
    assert!(s.undo());
    assert_eq!(s.markdown(), "say **hel**lo now hel**lo**\n");
    assert!(s.redo());
    assert_eq!(s.markdown(), "say **bye** now bye\n");
}

#[test]
fn deleting_a_match_inside_one_mark_leaves_the_rest_marked() {
    let mut s = session(&["abcabc"]);
    let id = s.block(0);
    let doc = s.doc();
    assert!(s.run(cmd::toggle_mark(&doc, &Selection::range(id, 0, 6), MarkKind::Italic, None)));
    assert!(replace_all(&mut s, "b", ""));
    assert_eq!(s.markdown(), "*acac*\n");
    assert_eq!(s.selection, Selection::caret(id, 3));
    // Deleting all of a block's text leaves an empty block, and a caret in it.
    assert!(replace_all(&mut s, "acac", ""));
    assert_eq!(s.text(0), "");
    assert_eq!(s.selection, Selection::caret(id, 0));
    assert!(!replace_all(&mut s, "a", "b"), "nothing is left to find");
}

#[test]
fn multibyte_replacements_keep_offsets_right_in_every_block() {
    let mut s = session(&["日本 and 日本 and 日本", "é👍é👍é", "none here"]);
    assert!(replace_all(&mut s, "日本", "x"));
    assert_eq!(s.text(0), "x and x and x");
    assert_eq!(s.selection, Selection::caret(s.block(0), 13));
    assert!(replace_all(&mut s, "x", "👨\u{200d}👩\u{200d}👧"));
    let family = "👨\u{200d}👩\u{200d}👧";
    assert_eq!(s.text(0), format!("{family} and {family} and {family}"));
    assert_eq!(s.selection, Selection::caret(s.block(0), s.text(0).len()));
    assert!(replace_all(&mut s, "👍", "ok"));
    assert_eq!(s.text(1), "éokéoké");
    assert!(replace_all(&mut s, "É", "👍👍"));
    assert_eq!(s.text(1), "👍👍ok👍👍ok👍👍");
    assert_eq!(s.selection, Selection::caret(s.block(1), 28));
    // Another replica opened from this one reads the same text.
    let other = Session::join(&s, 2);
    assert_eq!(other.markdown(), s.markdown());
    for _ in 0..4 {
        assert!(s.undo());
    }
    assert_eq!((s.text(0), s.text(1)), ("日本 and 日本 and 日本".into(), "é👍é👍é".into()));
}

#[test]
fn the_caret_follows_the_last_block_named_and_matches_may_come_unsorted() {
    let mut s = session(&["aXbXc", "dXe"]);
    let (first, second) = (s.block(0), s.block(1));
    let doc = s.doc();
    // The second block is named first; the same match is named twice.
    let matches = vec![(second, 1..2), (first, 3..4), (first, 1..2), (first, 3..4)];
    let kept = cmd::replaceable_matches(&doc, &matches);
    assert_eq!(kept, vec![(second, vec![1..2]), (first, vec![1..2, 3..4])]);
    assert!(s.run(cmd::replace_matches(&doc, &matches, "long")));
    assert_eq!((s.text(0), s.text(1)), ("alongblongc".into(), "dlonge".into()));
    assert_eq!(s.selection, Selection::caret(first, 10));
    assert!(s.undo());
    assert_eq!((s.text(0), s.text(1)), ("aXbXc".into(), "dXe".into()));
}

#[test]
fn ranges_that_start_inside_a_character_or_run_backwards_are_left_out() {
    let s = session(&["aé👍b", "---"]);
    let id = s.block(0);
    let doc = s.doc();
    #[allow(clippy::reversed_empty_ranges)]
    let matches = vec![
        (id, 2..3),                       // starts inside "é"
        (id, 4..9),                       // starts inside the emoji
        (id, 3..5),                       // ends inside it
        (id, 5..2),                       // backwards
        (id, usize::MAX - 1..usize::MAX), // far outside
        (id, 8..usize::MAX),
        (id, 0..0),
    ];
    assert!(cmd::replaceable_matches(&doc, &matches).is_empty());
    assert_eq!(cmd::replace_matches(&doc, &matches, "z"), None);
    // The whole text, and touching ranges, are fine.
    let whole = vec![(id, 0..1), (id, 1..3), (id, 3..7), (id, 7..8)];
    assert_eq!(cmd::replaceable_matches(&doc, &whole), vec![(id, vec![0..1, 1..3, 3..7, 7..8])]);
}

#[test]
fn matches_from_an_older_document_do_not_panic_and_keep_the_document_valid() {
    let mut s = session(&["one two one two one"]);
    let stale = s.doc();
    let matches = cmd::find_text(&stale, "one");
    assert!(replace_all(&mut s, "one two ", ""));
    assert_eq!(s.text(0), "one");
    // Against the new text only the first old match still fits.
    let doc = s.doc();
    assert_eq!(cmd::replaceable_matches(&doc, &matches), vec![(s.block(0), vec![0..3])]);
    // A transaction built for the old text is refused whole by the new one.
    let old = cmd::replace_matches(&stale, &matches, "1");
    assert!(!s.run(old));
    assert_eq!(s.text(0), "one");
    assert!(s.undo());
    assert_eq!(s.text(0), "one two one two one");
}

#[test]
fn a_replacement_over_the_text_limit_changes_nothing() {
    let mut s = session(&["keep", "start"]);
    let id = s.block(1);
    let line = "a ".repeat(600);
    s.selection = Selection::caret(id, 5);
    let doc = s.doc();
    assert!(s.run(cmd::insert_text(&doc, &s.selection, &line, None)));
    let before = s.markdown();
    // 600 matches of 2 KiB each pass the limit of 1 MiB a block,
    // though no single one does.
    let big = "b".repeat(2048);
    let doc = s.doc();
    let matches = cmd::find_text(&doc, "a");
    assert_eq!(matches.len(), 601);
    assert!(!s.run(cmd::replace_matches(&doc, &matches, &big)));
    assert_eq!(s.markdown(), before);
    assert!(s.doc().get(id).unwrap().content.len() <= s.doc().limits().text_bytes);
    // History is as it was: one undo takes back the typing before.
    assert!(s.undo());
    assert_eq!(s.text(1), "");
    assert!(s.redo());
    assert_eq!(s.markdown(), before);
    // A replacement that fits still goes through afterwards.
    assert!(replace_all(&mut s, "a ", "b"));
    assert_eq!(s.text(1), format!("start{}", "b".repeat(600)));
}

#[test]
fn replace_all_on_two_replicas_converges() {
    let mut a = session(&["cat cat cat", "a cat"]);
    let mut b = Session::join(&a, 2);
    assert!(replace_all(&mut a, "cat", "lion"));
    assert!(replace_all(&mut b, "CAT", "ox"));
    b.selection = Selection::caret(b.block(1), 0);
    let doc = b.doc();
    assert!(b.run(cmd::insert_text(&doc, &b.selection, "not ", None)));
    sync(&mut a, &mut b);
    assert_eq!(a.markdown(), b.markdown());
    let doc = a.doc();
    assert!(cmd::find_text(&doc, "cat").is_empty());
    assert!(a.text(1).starts_with("not a "));
    // Finding again in what came back is safe to replace.
    assert!(replace_all(&mut a, "o", "0"));
    sync(&mut a, &mut b);
    assert_eq!(a.markdown(), b.markdown());
}

#[test]
fn replacing_twice_is_stable_and_many_blocks_are_one_step() {
    let lines: Vec<String> = (0..200).map(|at| format!("row {at} of rows")).collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let mut s = session(&lines);
    let before = s.markdown();
    let doc = s.doc();
    let matches = cmd::find_text(&doc, "row");
    assert_eq!(matches.len(), 400);
    let kept: usize =
        cmd::replaceable_matches(&doc, &matches).iter().map(|(_, ranges)| ranges.len()).sum();
    assert_eq!(kept, 400);
    assert!(s.run(cmd::replace_matches(&doc, &matches, "ROW")));
    // Case alone changed, so the same search finds the same places.
    assert_eq!(cmd::find_text(&s.doc(), "row"), matches);
    assert_eq!(s.selection, Selection::caret(s.block(199), "row 199 of row".len()));
    assert!(s.undo());
    assert_eq!(s.markdown(), before);
}

#[test]
#[ignore = "issue #53"]
fn a_final_sigma_is_found_whatever_its_case() {
    let doc = session(&["ΟΔΟΣ οδος"]).doc();
    assert_eq!(ranges(&doc, "οδος"), [vec![0..8, 9..17]]);
    assert_eq!(ranges(&doc, "ΟΔΟΣ"), [vec![0..8, 9..17]]);
}
