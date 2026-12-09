// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Marks that start or end on a space are written with their
//! delimiters next to text, so they read back as marks.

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

fn marked(text: &str, range: std::ops::Range<usize>, mark: Mark) -> InlineText {
    let mut out = InlineText::plain(text);
    out.add_mark(range, &mark).expect("a range in the text");
    out
}

fn the_text(doc: &Document) -> InlineText {
    let id = doc.root()[0];
    match &doc.get(id).expect("the first block").content {
        Content::Inline(text) => text.clone(),
        _ => panic!("a paragraph"),
    }
}

#[test]
fn a_mark_that_starts_on_a_space() {
    let doc = paragraph(marked("a b", 1..3, Mark::Bold));
    assert_eq!(to_markdown(&doc), "a **b**\n");
    assert_eq!(the_text(&read(&to_markdown(&doc))), marked("a b", 2..3, Mark::Bold));
}

#[test]
fn a_mark_that_ends_on_a_space() {
    let doc = paragraph(marked("a b", 0..2, Mark::Italic));
    assert_eq!(to_markdown(&doc), "*a* b\n");
}

#[test]
fn a_mark_on_spaces_only_is_not_written() {
    let doc = paragraph(marked("a  b", 1..3, Mark::Strike));
    assert_eq!(to_markdown(&doc), "a  b\n");
}

#[test]
fn spaces_inside_a_stretch_keep_the_mark() {
    let mut text = marked("a b c d", 1..6, Mark::Underline);
    text.add_mark(3..5, &Mark::Bold).expect("a range");
    let doc = paragraph(text);
    assert_eq!(to_markdown(&doc), "a <u>b **c**</u> d\n");
}

/// The marks of every byte of `text`.
fn flags(text: &InlineText) -> Vec<[bool; 6]> {
    let mut out = Vec::new();
    for run in text.runs() {
        let m = &run.marks;
        out.extend(std::iter::repeat_n(
            [m.bold, m.italic, m.strike, m.underline, m.link.is_some(), m.highlight.is_some()],
            run.len,
        ));
    }
    out
}

/// What reads back matches what was written on every byte that is
/// not a space, and no space gains a mark.
fn assert_marks_kept(text: &str, written: &[[bool; 6]], back: &[[bool; 6]], why: &str) {
    assert_eq!(written.len(), back.len(), "{why}");
    for (at, byte) in text.bytes().enumerate() {
        if byte == b' ' {
            for flag in 0..6 {
                assert!(!back[at][flag] || written[at][flag], "{why}: a space gained a mark");
            }
        } else {
            assert_eq!(written[at], back[at], "{why}: byte {at}");
        }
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
fn random_marks_on_text_with_spaces_read_back() {
    let mut rng = Seeded(0x5eed_1280);
    let all = [
        Mark::Bold,
        Mark::Italic,
        Mark::Strike,
        Mark::Underline,
        Mark::Link("https://example.com".into()),
        Mark::Highlight(DEFAULT_HIGHLIGHT.into()),
    ];
    for case in 0..3000 {
        let len = 1 + rng.below(12);
        let mut text: String = (0..len).map(|_| b"ab "[rng.below(3)] as char).collect();
        text.insert(0, 'x');
        text.push('y');
        let mut rich = InlineText::plain(&text);
        for _ in 0..rng.below(5) {
            let start = rng.below(text.len());
            let end = start + 1 + rng.below(text.len() - start);
            rich.add_mark(start..end, &all[rng.below(all.len())]).expect("a range in the text");
        }
        let doc = paragraph(rich.clone());
        let written = to_markdown(&doc);
        let back = the_text(&read(&written));
        assert_eq!(back.text(), text, "case {case}: {written:?}");
        let why = format!("case {case}: {written:?} from {:?}", rich.runs());
        assert_marks_kept(&text, &flags(&rich), &flags(&back), &why);
        // A second round keeps the text and the marks again.
        let again = the_text(&read(&to_markdown(&paragraph(back.clone()))));
        assert_eq!(again.text(), text, "{why}");
        assert_marks_kept(&text, &flags(&back), &flags(&again), &why);
    }
}
