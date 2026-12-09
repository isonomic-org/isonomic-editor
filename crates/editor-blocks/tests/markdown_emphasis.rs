// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Nested and adjacent marks keep their text and their marks through
//! writing and reading Markdown.

use std::sync::Arc;

use editor_blocks::standard_registry;
use editor_formats::*;
use editor_model::*;

fn read(text: &str) -> Document {
    from_markdown(text, Arc::new(standard_registry()), &mut SeqIds::new(7))
}

/// Reading, writing and reading again gives the same document.
fn assert_stable(source: &str) -> String {
    let first = read(source);
    let written = to_markdown(&first);
    let second = read(&written);
    assert_eq!(to_json_string(&first), to_json_string(&second), "{source:?} wrote {written:?}");
    written
}

#[test]
fn bold_and_italic_together() {
    assert_eq!(assert_stable("**_a_**"), "**_a_**\n");
    assert_stable("***a***");
}

#[test]
fn italic_then_bold() {
    assert_eq!(assert_stable("_a_**b**"), "_a_**b**\n");
    assert_stable("**a**_b_");
}

#[test]
fn italic_inside_bold() {
    assert_eq!(assert_stable("**a *b* c**"), "**a *b* c**\n");
}

#[test]
fn bold_inside_italic() {
    assert_eq!(assert_stable("*a **b** c*"), "*a **b** c*\n");
}

#[test]
fn a_second_round_trip_adds_nothing() {
    for source in ["**_a_**", "_a_**b**", "**a *b* c**", "*a **b** c*"] {
        let once = to_markdown(&read(source));
        assert_eq!(to_markdown(&read(&once)), once, "{source:?}");
    }
}

#[test]
fn italic_that_touches_no_bold_is_written_with_asterisks() {
    assert_eq!(assert_stable("o*ne* and *two*"), "o*ne* and *two*\n");
}

fn bold() -> Mark {
    Mark::Bold
}

fn italic() -> Mark {
    Mark::Italic
}

fn strike() -> Mark {
    Mark::Strike
}

fn underline() -> Mark {
    Mark::Underline
}

fn highlight() -> Mark {
    Mark::Highlight(DEFAULT_HIGHLIGHT.into())
}

fn link() -> Mark {
    Mark::Link("https://example.com/a".into())
}

/// Every set of the given marks on each of three letters: what is
/// written reads back as the same text with the same marks.
fn every_combination_round_trips(marks: [fn() -> Mark; 4]) {
    let sets = 1usize << marks.len();
    for case in 0..sets.pow(3) {
        let mut text = InlineText::plain("abc");
        for letter in 0..3 {
            let set = case / sets.pow(letter as u32) % sets;
            for (bit, mark) in marks.iter().enumerate() {
                if set & (1 << bit) != 0 {
                    text.add_mark(letter..letter + 1, &mark()).unwrap();
                }
            }
        }
        let mut doc = Document::new(Arc::new(standard_registry()));
        let draft = BlockDraft::new(BlockId(1), kinds::PARAGRAPH).text(text.clone());
        doc.apply(&Op::InsertBlock { parent: None, index: 0, block: draft }).unwrap();
        let written = to_markdown(&doc);
        let back = read(&written);
        let block = back.get(back.root()[0]).unwrap();
        let Content::Inline(read_text) = &block.content else { panic!("no inline text") };
        assert_eq!(read_text.text(), "abc", "{written:?}");
        assert_eq!(read_text.runs(), text.runs(), "{written:?}");
    }
}

#[test]
fn bold_italic_strike_and_links_on_three_runs_round_trip() {
    every_combination_round_trips([bold, italic, strike, link]);
}

#[test]
fn bold_italic_underline_and_highlight_on_three_runs_round_trip() {
    every_combination_round_trips([bold, italic, underline, highlight]);
}
