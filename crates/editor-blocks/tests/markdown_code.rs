// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Code-marked text keeps its backticks and spaces through writing and
//! reading Markdown, and a lone pair of backticks is text.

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

/// `before`, then `code` marked as code, then `after`.
fn with_code(before: &str, code: &str, after: &str) -> InlineText {
    let mut text = InlineText::plain(&format!("{before}{code}{after}"));
    let start = before.len();
    text.add_mark(start..start + code.len(), &Mark::Code).expect("a range in the text");
    text
}

fn assert_kept(text: &InlineText) -> String {
    let written = to_markdown(&paragraph(text.clone()));
    let back = the_text(&read(&written));
    assert_eq!(back.text(), text.text(), "{written:?}");
    assert_eq!(back.runs(), text.runs(), "{written:?}");
    assert_eq!(to_markdown(&paragraph(back)), written, "a second round");
    written
}

#[test]
fn a_backtick_in_code_is_kept() {
    assert_eq!(assert_kept(&with_code("x ", "a`b", "")), "x ``a`b``\n");
    assert_eq!(assert_kept(&with_code("x ", "`a``", " y")), "x ``` `a`` ``` y\n");
    assert_eq!(assert_kept(&with_code("x ", " a ", "")), "x `  a  `\n");
}

#[test]
fn code_that_starts_a_paragraph_with_backticks_is_not_a_fence() {
    assert_eq!(assert_kept(&with_code("", "``", " y")), "``` `` ``` y\n");
}

#[test]
fn an_empty_code_span_is_text() {
    for source in ["``", "a `` b", "a ```` b"] {
        let text = the_text(&read(source));
        assert_eq!(text.text(), source);
        assert!(text.runs().iter().all(|run| !run.marks.code), "{source:?}");
    }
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
fn random_code_text_reads_back() {
    let mut rng = Seeded(0xc0de_5eed);
    let pieces = ["a", "`", "``", " ", "\\", "*", "<u>"];
    let text = |rng: &mut Seeded, at_least: usize| -> String {
        (0..at_least + rng.below(6)).map(|_| pieces[rng.below(pieces.len())]).collect()
    };
    for _ in 0..3000 {
        let (before, code, after) = (text(&mut rng, 0), text(&mut rng, 1), text(&mut rng, 0));
        if code.trim().is_empty() {
            continue;
        }
        // Spaces at the ends of a paragraph are not kept.
        let before = format!("x{before}");
        let after = format!("{after}y");
        assert_kept(&with_code(&before, &code, &after));
    }
}
