// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The plain text reader: every line a paragraph, atoms dropped, and
//! lines the limits refuse left out.

use std::sync::Arc;

use editor_formats::{from_plain_text, to_plain_text};
use editor_model::{ATOM_CHAR, Document, Limits, Registry, SeqIds, kinds};

fn read(text: &str) -> Document {
    from_plain_text(text, Arc::new(Registry::new()), &mut SeqIds::new(1))
}

fn texts(doc: &Document) -> Vec<String> {
    doc.flat().iter().map(|id| doc.get(*id).unwrap().content.text().to_owned()).collect()
}

#[test]
fn each_line_is_a_paragraph_with_no_markdown_read() {
    let doc = read("# one\r\n- **two**\n\nthree");
    assert_eq!(texts(&doc), ["# one", "- **two**", "", "three"]);
    for id in doc.flat() {
        let block = doc.get(id).unwrap();
        assert!(block.kind.is(kinds::PARAGRAPH));
        assert!(block.content.to_inline().runs().iter().all(|run| run.marks.is_plain()));
        assert_eq!(doc.parent(id), None, "nothing is nested");
    }
    assert!(read("").root().is_empty());
}

#[test]
fn atom_placeholders_are_dropped() {
    let doc = read(&format!("{ATOM_CHAR}a{ATOM_CHAR}b\n{ATOM_CHAR}\nc"));
    assert_eq!(texts(&doc), ["ab", "", "c"]);
    assert!(!to_plain_text(&doc).contains(ATOM_CHAR));
}

#[test]
fn a_line_longer_than_the_text_limit_is_cut_to_it() {
    let limit = Limits::default().text_bytes;
    let long = "x".repeat(limit + 1);
    let doc = read(&format!("before\n{long}\nafter"));
    assert_eq!(texts(&doc), ["before".to_owned(), "x".repeat(limit), "after".to_owned()]);
}

#[test]
fn lines_past_the_block_limit_are_left_out() {
    let limit = Limits::default().blocks;
    let doc = read(&"line\n".repeat(limit + 3));
    assert_eq!(doc.flat().len(), limit);
}
