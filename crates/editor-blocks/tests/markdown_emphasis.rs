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

fn runs_of(source: &str) -> Vec<(String, bool, bool)> {
    let doc = read(source);
    let block = doc.get(doc.root()[0]).unwrap();
    let Content::Inline(text) = &block.content else { panic!("no inline text") };
    text.spans()
        .map(|(span, run)| (text.text()[span].to_owned(), run.marks.bold, run.marks.italic))
        .collect()
}

fn run(text: &str, bold: bool, italic: bool) -> (String, bool, bool) {
    (text.to_owned(), bold, italic)
}

#[test]
fn bold_that_ends_in_italic_closes_both() {
    let both = [run("bold ", true, false), run("both", true, true)];
    assert_eq!(runs_of("**bold *both***"), both);
    assert_eq!(runs_of("*a **b***"), [run("a ", false, true), run("b", true, true)]);
    assert_eq!(runs_of("***a** b*"), [run("a", true, true), run(" b", false, true)]);
    assert_eq!(runs_of("*a***b**"), [run("a", false, true), run("b", true, false)]);
}

#[test]
fn underscores_inside_a_word_are_text() {
    for source in ["snake_case_name", "a_b_c", "x_y", "2_000_000"] {
        assert_eq!(runs_of(source), [run(source, false, false)], "{source:?}");
    }
    assert_eq!(runs_of("_a_ b"), [run("a", false, true), run(" b", false, false)]);
    assert_eq!(runs_of("__init__"), [run("init", true, false)]);
    assert_eq!(runs_of("a _b_"), [run("a ", false, false), run("b", false, true)]);
}

/// A fixed-seed generator, so the test is the same on every run.
struct Seeded(u64);

impl Seeded {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// Random bold, italic, strikethrough and link ranges on text with no
/// spaces, so every delimiter stands next to a letter, a digit or a
/// literal `*` or `_`: the text and every mark read back, twice.
#[test]
fn random_bold_and_italic_next_to_letters_read_back() {
    let mut rng = Seeded(0x0e_3a51_5eed);
    let all = [bold, italic, bold, italic, strike, link];
    for case in 0..5000 {
        let len = 1 + rng.below(10);
        let text: String = (0..len).map(|_| b"ab1_*"[rng.below(5)] as char).collect();
        let mut rich = InlineText::plain(&text);
        for _ in 0..1 + rng.below(5) {
            let start = rng.below(len);
            let end = start + 1 + rng.below(len - start);
            rich.add_mark(start..end, &all[rng.below(all.len())]()).unwrap();
        }
        let mut doc = Document::new(Arc::new(standard_registry()));
        let draft = BlockDraft::new(BlockId(1), kinds::PARAGRAPH).text(rich.clone());
        doc.apply(&Op::InsertBlock { parent: None, index: 0, block: draft }).unwrap();
        let written = to_markdown(&doc);
        let back = read(&written);
        let block = back.get(back.root()[0]).unwrap();
        let Content::Inline(read_text) = &block.content else { panic!("no inline text") };
        assert_eq!(read_text.text(), text, "case {case}: {written:?}");
        assert_eq!(read_text.runs(), rich.runs(), "case {case}: {written:?}");
        assert_eq!(to_markdown(&back), written, "case {case}");
    }
}
