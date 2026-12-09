// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Line breaks inside a paragraph keep through writing and reading
//! Markdown.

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
    assert_eq!(doc.root().len(), 1, "one block");
    let block = doc.get(doc.root()[0]).expect("a block");
    assert!(block.kind.is(kinds::PARAGRAPH), "a paragraph");
    match &block.content {
        Content::Inline(text) => text.clone(),
        _ => panic!("inline text"),
    }
}

#[test]
fn a_line_break_is_written_with_a_backslash_and_reads_back() {
    let doc = paragraph(InlineText::plain("one\ntwo\n  three"));
    let written = to_markdown(&doc);
    assert_eq!(written, "one\\\ntwo\\\n  three\n");
    assert_eq!(the_text(&read(&written)).text(), "one\ntwo\n  three");
}

#[test]
fn both_forms_of_a_line_break_are_read() {
    assert_eq!(the_text(&read("a\\\nb")).text(), "a\nb");
    assert_eq!(the_text(&read("a  \nb")).text(), "a\nb");
    // A soft line end is a space, an escaped backslash is text.
    assert_eq!(the_text(&read("a\n  b")).text(), "a b");
    assert_eq!(the_text(&read("a\\\\\nb")).text(), "a\\ b");
    // A backslash that ends the paragraph is text.
    assert_eq!(the_text(&read("a\\")).text(), "a\\");
}

#[test]
fn a_line_break_at_the_end_is_dropped() {
    let written = to_markdown(&paragraph(InlineText::plain("a\n")));
    assert_eq!(written, "a\n");
}

#[test]
fn a_line_after_a_break_that_looks_like_a_block_stays_in_the_paragraph() {
    let text = "a\n- b\n# c\n> d\n1. e\n---";
    let written = to_markdown(&paragraph(InlineText::plain(text)));
    assert_eq!(the_text(&read(&written)).text(), text, "{written:?}");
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

fn flags(text: &InlineText) -> Vec<[bool; 3]> {
    let mut out = Vec::new();
    for run in text.runs() {
        let m = &run.marks;
        out.extend(std::iter::repeat_n([m.bold, m.italic, m.code], run.len));
    }
    out
}

#[test]
fn random_text_with_line_breaks_reads_back() {
    let mut rng = Seeded(0x0b4e_a450);
    let pieces = ["a", "b", " ", "\n", "\n", "\\", "-", "#", ">", "1.", "  "];
    let marks = [Mark::Bold, Mark::Italic, Mark::Code];
    for case in 0..3000 {
        let body: String =
            (0..1 + rng.below(12)).map(|_| pieces[rng.below(pieces.len())]).collect();
        let text = format!("x{body}y");
        let mut rich = InlineText::plain(&text);
        for _ in 0..rng.below(3) {
            let start = rng.below(text.len());
            let end = start + 1 + rng.below(text.len() - start);
            rich.add_mark(start..end, &marks[rng.below(marks.len())]).expect("a range");
        }
        let written = to_markdown(&paragraph(rich.clone()));
        let back = the_text(&read(&written));
        assert_eq!(back.text(), text, "case {case}: {written:?}");
        // Whitespace may lose a mark at the end of a marked stretch;
        // every other character keeps its marks.
        let (before, after) = (flags(&rich), flags(&back));
        for (at, byte) in text.bytes().enumerate() {
            if !byte.is_ascii_whitespace() {
                assert_eq!(before[at], after[at], "case {case}: {written:?} at {at}");
            }
        }
        assert_eq!(to_markdown(&paragraph(back)), to_markdown(&read(&written)), "case {case}");
    }
}

#[test]
fn a_non_breaking_space_next_to_a_line_break_is_text() {
    // Only ASCII whitespace is dropped at the end of a paragraph; a
    // non-breaking space is text, also last in the document.
    let texts = |doc: &Document| -> Vec<String> {
        doc.root().iter().map(|id| doc.get(*id).unwrap().content.text().to_string()).collect()
    };
    for (text, back) in
        [("\u{a0}\n", "\u{a0}"), ("x\n\u{a0}", "x\n\u{a0}"), ("a\u{a0}\n", "a\u{a0}")]
    {
        for last in [false, true] {
            let mut doc = paragraph(InlineText::plain(text));
            if !last {
                let block =
                    BlockDraft::new(BlockId(2), kinds::PARAGRAPH).text(InlineText::plain("b"));
                doc.apply(&Op::InsertBlock { parent: None, index: 1, block }).unwrap();
            }
            let written = to_markdown(&doc);
            let expected: Vec<String> =
                if last { vec![back.into()] } else { vec![back.into(), "b".into()] };
            assert_eq!(texts(&read(&written)), expected, "{text:?} wrote {written:?}");
        }
    }
}
