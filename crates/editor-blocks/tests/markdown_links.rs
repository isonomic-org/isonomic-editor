// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Link addresses keep every character through writing and reading
//! Markdown: spaces, parentheses, angle brackets, backslashes and
//! percent signs.

use std::sync::Arc;

use editor_blocks::standard_registry;
use editor_formats::*;
use editor_model::*;

fn read(text: &str) -> Document {
    from_markdown(text, Arc::new(standard_registry()), &mut SeqIds::new(7))
}

fn linked(url: &str) -> Document {
    let mut text = InlineText::plain("x");
    text.add_mark(0..1, &Mark::Link(url.into())).expect("a range in the text");
    let mut doc = Document::new(Arc::new(standard_registry()));
    let block = BlockDraft::new(BlockId(1), kinds::PARAGRAPH).text(text);
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block }).expect("a paragraph");
    doc
}

fn address(doc: &Document) -> Option<String> {
    let block = doc.get(doc.root()[0])?;
    match &block.content {
        Content::Inline(text) => text.runs()[0].marks.link.clone(),
        _ => None,
    }
}

fn assert_kept(url: &str) -> String {
    let written = to_markdown(&linked(url));
    assert_eq!(address(&read(&written)).as_deref(), Some(url), "{written:?}");
    written
}

#[test]
fn an_encoded_parenthesis_is_kept() {
    assert_eq!(
        assert_kept("https://example.com/a_%28b%29"),
        "[x](https://example.com/a_%28b%29)\n"
    );
}

#[test]
fn an_address_with_a_space_or_parentheses_is_written_in_angle_brackets() {
    assert_eq!(assert_kept("https://example.com/a b"), "[x](<https://example.com/a b>)\n");
    assert_eq!(assert_kept("https://example.com/a)"), "[x](<https://example.com/a)>)\n");
    assert_eq!(assert_kept("a<b>\\"), "[x](<a\\<b\\>\\\\>)\n");
}

#[test]
fn escapes_in_a_plain_address_are_read() {
    let doc = read("[x](https://example.com/a\\)b\\c)");
    assert_eq!(address(&doc).as_deref(), Some("https://example.com/a)b\\c"));
}

#[test]
fn angle_brackets_not_followed_by_the_closing_parenthesis_are_text() {
    let doc = read("[x](<a>b)");
    assert_eq!(address(&doc).as_deref(), Some("<a>b"));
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
fn random_addresses_read_back() {
    let mut rng = Seeded(0x11_4e5);
    let pieces = ["a", " ", "(", ")", "<", ">", "\\", "%29", "%28", "*", "_", "]", "[", "é", "\t"];
    for case in 0..3000 {
        let url: String = (0..1 + rng.below(10)).map(|_| pieces[rng.below(pieces.len())]).collect();
        let written = assert_kept(&url);
        assert_eq!(to_markdown(&read(&written)), written, "case {case}");
    }
}
