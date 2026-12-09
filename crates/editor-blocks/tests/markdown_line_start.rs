// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What starts a block in Markdown: only ASCII whitespace is indent,
//! and only a `#` run followed by a space or by nothing is a heading.

use std::sync::Arc;

use editor_blocks::standard_registry;
use editor_formats::*;
use editor_model::*;

const NBSP: char = '\u{a0}';

fn read(text: &str) -> Document {
    from_markdown(text, Arc::new(standard_registry()), &mut SeqIds::new(7))
}

/// The blocks' types and texts, in document order.
fn shape(doc: &Document) -> Vec<(String, String)> {
    let block = |id: &BlockId| doc.get(*id).unwrap();
    doc.flat()
        .iter()
        .map(|id| (block(id).kind.to_string(), block(id).content.text().into()))
        .collect()
}

fn paragraph(text: &str) -> Vec<(String, String)> {
    vec![(kinds::PARAGRAPH.to_string(), text.to_string())]
}

#[test]
fn a_marker_after_a_non_breaking_space_is_text() {
    for marker in ["# a", "## a", "- a", "* a", "1. a", "- [ ] a", "> a", "---"] {
        let source = format!("{NBSP}{marker}");
        assert_eq!(shape(&read(&source)), paragraph(&source), "{marker:?}");
        // Spaces and tabs before it are indent as before.
        let doc = read(&format!(" \t{NBSP}{marker}"));
        assert_eq!(shape(&doc), paragraph(&source), "{marker:?} after indent");
    }
    // Nor does a fence open after one; the fence on its own line does.
    let doc = read(&format!("{NBSP}```\n# a\n```"));
    let kinds_of: Vec<String> = shape(&doc).into_iter().map(|(kind, _)| kind).collect();
    assert_eq!(kinds_of, [kinds::PARAGRAPH, kinds::HEADING, kinds::CODE]);
}

#[test]
fn a_paragraph_that_starts_with_a_non_breaking_space_keeps_it() {
    let registry = Arc::new(standard_registry());
    for text in ["# a", "- a", "> a", "plain", "1. a", "---"] {
        let text = format!("{NBSP}{text}");
        let mut doc = Document::new(registry.clone());
        let block = BlockDraft::new(BlockId(1), kinds::PARAGRAPH).text(InlineText::plain(&text));
        doc.apply(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
        let written = to_markdown(&doc);
        assert_eq!(shape(&read(&written)), paragraph(&text), "{text:?} wrote {written:?}");
    }
}

#[test]
fn a_line_starting_with_a_hash_that_is_no_heading_continues_the_paragraph() {
    assert_eq!(shape(&read("#Tag\n##\tTab")), paragraph("#Tag ##\tTab"));
    assert_eq!(shape(&read("see\n#Tag")), paragraph("see #Tag"));
    assert_eq!(shape(&read("see\n#\ttab")), paragraph("see #\ttab"));
    // A heading still ends the paragraph above it.
    let doc = read("see\n# Title\n#\nafter");
    let kinds_of: Vec<String> = shape(&doc).into_iter().map(|(kind, _)| kind).collect();
    assert_eq!(kinds_of, [kinds::PARAGRAPH, kinds::HEADING, kinds::HEADING, kinds::PARAGRAPH]);
    let written = to_markdown(&read("see\n#Tag"));
    assert_eq!(shape(&read(&written)), paragraph("see #Tag"), "{written:?}");
}
