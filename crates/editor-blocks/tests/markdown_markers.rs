// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A paragraph whose text starts with a block marker stays a paragraph
//! through writing and reading Markdown.

use std::sync::Arc;

use editor_blocks::standard_registry;
use editor_formats::*;
use editor_model::*;

fn read(text: &str) -> Document {
    from_markdown(text, Arc::new(standard_registry()), &mut SeqIds::new(7))
}

/// Reading, writing and reading again gives the same document.
fn assert_stable(source: &str) {
    let first = read(source);
    let written = to_markdown(&first);
    let second = read(&written);
    assert_eq!(to_json_string(&first), to_json_string(&second), "{source:?} wrote {written:?}");
}

fn paragraph(text: &str) -> Document {
    let mut doc = Document::new(Arc::new(standard_registry()));
    let draft = BlockDraft::new(BlockId(1), kinds::PARAGRAPH).text(InlineText::plain(text));
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block: draft }).unwrap();
    doc
}

#[test]
fn a_paragraph_that_starts_with_a_block_marker_stays_a_paragraph() {
    for source in ["\\- x", "\\+ x", "1\\. x", "\\# x", "\\> x", "\\---", "\t- b", "12\\. x"] {
        let doc = read(source);
        assert_eq!(doc.len(), 1, "{source:?}");
        assert!(doc.get(doc.root()[0]).unwrap().kind.is(kinds::PARAGRAPH), "{source:?}");
        assert_stable(source);
    }
}

#[test]
fn a_written_paragraph_keeps_its_text_and_type() {
    let cases = [
        "- x",
        "+ x",
        "* x",
        "1. x",
        "1) x",
        "# x",
        "## x",
        "#x",
        "> x",
        ">",
        "---",
        "***",
        "___",
        "-",
        "+",
        "1.",
        "- [ ] x",
        "```",
        "2024. was a year",
        "-1 degrees",
        "a - b",
    ];
    for text in cases {
        let doc = paragraph(text);
        let written = to_markdown(&doc);
        let back = read(&written);
        assert_eq!(back.len(), 1, "{text:?} wrote {written:?}");
        let block = back.get(back.root()[0]).unwrap();
        assert!(block.kind.is(kinds::PARAGRAPH), "{text:?} wrote {written:?}");
        assert_eq!(block.content.text(), text, "{text:?} wrote {written:?}");
    }
}

#[test]
fn text_without_a_leading_marker_is_written_as_it_was() {
    assert_eq!(to_markdown(&paragraph("a - b")), "a - b\n");
    assert_eq!(to_markdown(&paragraph("- x")), "\\- x\n");
    assert_eq!(to_markdown(&paragraph("1. x")), "1\\. x\n");
}
