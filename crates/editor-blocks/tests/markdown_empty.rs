// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Empty paragraphs, headings and list items keep their type through
//! writing and reading Markdown, wherever they are in the document.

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

/// The blocks' types and texts, in document order.
fn shape(doc: &Document) -> Vec<(String, String)> {
    let block = |id: &BlockId| doc.get(*id).unwrap();
    doc.flat()
        .iter()
        .map(|id| (block(id).kind.to_string(), block(id).content.text().into()))
        .collect()
}

fn doc_of(blocks: Vec<BlockDraft>) -> Document {
    let mut doc = Document::new(Arc::new(standard_registry()));
    for (index, block) in blocks.into_iter().enumerate() {
        doc.apply(&Op::InsertBlock { parent: None, index, block }).unwrap();
    }
    doc
}

fn heading(id: u128, level: i64) -> BlockDraft {
    BlockDraft::new(BlockId(id), kinds::HEADING).prop("level", PropValue::Int(level))
}

fn text(id: u128, kind: &str, text: &str) -> BlockDraft {
    BlockDraft::new(BlockId(id), kind).text(InlineText::plain(text))
}

#[test]
fn an_empty_heading_stays_a_heading() {
    let doc = doc_of(vec![heading(1, 2), text(2, kinds::PARAGRAPH, "body")]);
    let written = to_markdown(&doc);
    assert_eq!(written, "## \n\nbody\n");
    let back = read(&written);
    assert_eq!(shape(&back), shape(&doc), "{written:?}");
    let level = back.get(back.root()[0]).unwrap().props.get("level").and_then(PropValue::as_int);
    assert_eq!(level, Some(2));
}

#[test]
fn an_empty_heading_at_the_end_or_alone_stays_a_heading() {
    for level in 1..=3 {
        let doc = doc_of(vec![text(1, kinds::PARAGRAPH, "a"), heading(2, level)]);
        let back = read(&to_markdown(&doc));
        assert_eq!(shape(&back), shape(&doc));
        let doc = doc_of(vec![heading(1, level)]);
        assert_eq!(shape(&read(&to_markdown(&doc))), shape(&doc));
    }
    for source in ["#", "##", "###", "# ", "a\n\n##\n\nb"] {
        assert_stable(source);
    }
}

#[test]
fn a_hash_with_text_and_no_space_is_still_a_paragraph() {
    let doc = read("#tag");
    assert_eq!(shape(&doc), [(kinds::PARAGRAPH.to_string(), "#tag".to_string())]);
}

#[test]
fn an_empty_last_list_item_keeps_its_type() {
    for source in ["- a\n- ", "1. a\n2. ", "- [x] a\n- [ ] "] {
        let doc = read(source);
        assert_eq!(doc.len(), 2, "{source:?}");
        assert_eq!(doc.get(doc.root()[0]).unwrap().kind, doc.get(doc.root()[1]).unwrap().kind);
        assert_stable(source);
    }
}

#[test]
fn empty_list_items_keep_their_type_anywhere() {
    for kind in [kinds::BULLETED, kinds::NUMBERED, kinds::TODO] {
        let doc = doc_of(vec![text(1, kind, "a"), text(2, kind, ""), text(3, kind, "")]);
        let back = read(&to_markdown(&doc));
        assert_eq!(shape(&back), shape(&doc), "{kind}");
        let doc = doc_of(vec![text(1, kind, ""), text(2, kinds::PARAGRAPH, "after")]);
        assert_eq!(shape(&read(&to_markdown(&doc))), shape(&doc), "{kind}");
    }
}

#[test]
fn a_bare_marker_is_an_empty_item() {
    for (source, kind) in [
        ("-", kinds::BULLETED),
        ("*", kinds::BULLETED),
        ("1.", kinds::NUMBERED),
        ("- [ ]", kinds::TODO),
    ] {
        let doc = read(source);
        assert_eq!(shape(&doc), [(kind.to_string(), String::new())], "{source:?}");
    }
    let doc = read("- [x]");
    let checked = doc.get(doc.root()[0]).unwrap().props.get("checked").and_then(PropValue::as_bool);
    assert_eq!(checked, Some(true));
    // A marker that runs into its text is not a marker.
    for (source, kind) in [
        ("-1 degrees", kinds::PARAGRAPH),
        ("**bold**", kinds::PARAGRAPH),
        ("1.5 litres", kinds::PARAGRAPH),
        ("- [ ]x", kinds::BULLETED),
    ] {
        assert_eq!(shape(&read(source))[0].0, kind, "{source:?}");
    }
}

#[test]
fn an_empty_paragraph_is_written_as_a_line_of_its_own() {
    let doc = doc_of(vec![
        text(1, kinds::PARAGRAPH, "a"),
        text(2, kinds::PARAGRAPH, ""),
        text(3, kinds::PARAGRAPH, "b"),
    ]);
    let written = to_markdown(&doc);
    assert_eq!(written, "a\n\n&nbsp;\n\nb\n");
    assert_eq!(shape(&read(&written)), shape(&doc));
}

#[test]
fn empty_paragraphs_keep_their_place_anywhere() {
    let p = |id, body| text(id, kinds::PARAGRAPH, body);
    let documents = [
        vec![p(1, ""), p(2, "a")],
        vec![p(1, ""), p(2, ""), p(3, "")],
        vec![p(1, ""), p(2, "a"), p(3, "")],
        vec![text(1, kinds::BULLETED, "a"), p(2, ""), text(3, kinds::BULLETED, "b")],
        vec![heading(1, 1), p(2, ""), text(3, kinds::QUOTE, "q"), p(4, "")],
        vec![p(1, "a"), p(2, ""), text(3, kinds::CODE, "x"), p(4, " "), p(5, "\t")],
    ];
    for blocks in documents {
        let doc = doc_of(blocks);
        let written = to_markdown(&doc);
        let back = read(&written);
        let kinds_of =
            |doc: &Document| shape(doc).into_iter().map(|(kind, _)| kind).collect::<Vec<_>>();
        assert_eq!(kinds_of(&back), kinds_of(&doc), "{written:?}");
        assert_stable(&written);
    }
}

#[test]
fn a_paragraph_with_the_empty_line_as_its_text_keeps_it() {
    for body in ["&nbsp;", " &nbsp; ", "a\n&nbsp;"] {
        let doc = doc_of(vec![text(1, kinds::PARAGRAPH, body), text(2, kinds::PARAGRAPH, "")]);
        let written = to_markdown(&doc);
        let back = read(&written);
        assert_eq!(back.len(), 2, "{written:?}");
        assert_eq!(shape(&back)[1], (kinds::PARAGRAPH.to_string(), String::new()));
        assert!(shape(&back)[0].1.contains("&nbsp;"), "{written:?}");
    }
    // Read from elsewhere, the line alone ends the paragraph above it.
    let expected: Vec<_> =
        ["a", "", "b"].map(|body| (kinds::PARAGRAPH.to_string(), body.to_string())).into();
    assert_eq!(shape(&read("a\n&nbsp;\nb")), expected);
}

#[test]
fn the_empty_paragraph_normalization_puts_back_is_not_written() {
    let p = |id, body| text(id, kinds::PARAGRAPH, body);
    // As the only block, or after a block with no text, reading puts it
    // back, so it is left out; after text it is written.
    assert_eq!(to_markdown(&doc_of(vec![p(1, "")])), "\n");
    let divider = BlockDraft::new(BlockId(1), kinds::DIVIDER);
    assert_eq!(to_markdown(&doc_of(vec![divider, p(2, "")])), "---\n");
    assert_eq!(to_markdown(&doc_of(vec![p(1, "a"), p(2, "")])), "a\n\n&nbsp;\n");
}
