// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Code spans bind before marks: a delimiter inside code that sits in
//! bold or italic is code, and never closes the mark around it.

use std::sync::Arc;

use editor_blocks::standard_registry;
use editor_formats::*;
use editor_model::*;

fn read(text: &str) -> Document {
    from_markdown(text, Arc::new(standard_registry()), &mut SeqIds::new(7))
}

fn paragraph(text: InlineText) -> Document {
    let mut doc = Document::new(Arc::new(standard_registry()));
    let block = BlockDraft::new(BlockId(1), kinds::PARAGRAPH).text(text);
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block }).expect("a paragraph");
    doc
}

fn the_text(doc: &Document) -> InlineText {
    match &doc.get(doc.root()[0]).expect("a block").content {
        Content::Inline(text) => text.clone(),
        _ => panic!("a paragraph"),
    }
}

/// Writes `text` and reads it back; it must come back the same.
fn assert_kept(text: &InlineText, case: &str) {
    let written = to_markdown(&paragraph(text.clone()));
    let back = the_text(&read(&written));
    assert_eq!(back.text(), text.text(), "{case}: {written:?}");
    assert_eq!(back.runs(), text.runs(), "{case}: {written:?}");
}

#[test]
fn a_delimiter_in_code_does_not_close_the_mark_around_it() {
    for (code, mark) in
        [("*", Mark::Italic), ("**", Mark::Bold), ("_", Mark::Italic), ("~~", Mark::Strike)]
    {
        let mut text = InlineText::plain(&format!("x a{code}b y"));
        text.add_mark(2..5 + code.len() - 1, &mark).unwrap();
        text.add_mark(3..3 + code.len(), &Mark::Code).unwrap();
        assert_kept(&text, code);
    }
    // As read from Markdown written by hand.
    let doc = read("*a `*` b*");
    let text = the_text(&doc);
    assert_eq!(text.text(), "a * b");
    assert!(text.runs().iter().all(|run| run.marks.italic), "{:?}", text.runs());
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

#[test]
fn random_marks_around_code_read_back() {
    let mut rng = Seeded(0x5eed_c0de);
    let pieces = ["a", "b", "*", "**", "_", "__", "`", "=", "~"];
    let marks = [Mark::Bold, Mark::Italic, Mark::Strike, Mark::Code, Mark::Code];
    for case in 0..10_000 {
        let body: String = (0..1 + rng.below(8)).map(|_| pieces[rng.below(pieces.len())]).collect();
        let source = format!("x{body}y");
        let mut text = InlineText::plain(&source);
        for _ in 0..1 + rng.below(3) {
            let start = 1 + rng.below(source.len() - 2);
            let end = start + 1 + rng.below(source.len() - 1 - start);
            text.add_mark(start..end, &marks[rng.below(marks.len())]).unwrap();
        }
        assert_kept(&text, &format!("case {case} {source:?}"));
    }
}

#[test]
fn a_backtick_in_a_link_address_starts_no_code_span() {
    for url in ["u`v", "u\\`v", "``", "a b`"] {
        let mut text = InlineText::plain("a b c d");
        text.add_mark(0..1, &Mark::Link(url.into())).unwrap();
        text.add_mark(4..5, &Mark::Italic).unwrap();
        text.add_mark(6..7, &Mark::Code).unwrap();
        assert_kept(&text, url);
    }
}
