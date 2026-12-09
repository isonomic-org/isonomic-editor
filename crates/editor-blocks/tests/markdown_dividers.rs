// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dividers in Markdown: every form reads as one divider, in the place
//! it was written, and text that only looks like one keeps its type.

use std::sync::Arc;

use editor_blocks::standard_registry;
use editor_formats::*;
use editor_model::*;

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

fn blocks(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter().map(|(kind, text)| (kind.to_string(), text.to_string())).collect()
}

#[test]
fn a_divider_right_after_a_paragraph_line_stays_after_it() {
    for divider in ["---", "***", "___", "----", "- - -", "* * *"] {
        let doc = read(&format!("text\n{divider}\nmore"));
        let expected =
            [(kinds::PARAGRAPH, "text"), (kinds::DIVIDER, ""), (kinds::PARAGRAPH, "more")];
        assert_eq!(shape(&doc), blocks(&expected), "{divider:?}");
    }
}

#[test]
fn every_divider_form_reads_as_one_divider() {
    for line in
        ["---", "***", "___", "----", "****", "_____", "- - -", "* * *", "_ _ _", "  -  -  -  "]
    {
        assert_eq!(shape(&read(line)), blocks(&[(kinds::DIVIDER, "")]), "{line:?}");
    }
    // A divider between list items ends the list.
    let doc = read("- a\n- - -\n- b");
    let expected = [(kinds::BULLETED, "a"), (kinds::DIVIDER, ""), (kinds::BULLETED, "b")];
    assert_eq!(shape(&doc), blocks(&expected));
}

#[test]
fn lines_that_only_look_like_dividers_are_not_dividers() {
    assert_eq!(shape(&read("--")), blocks(&[(kinds::PARAGRAPH, "--")]));
    assert_eq!(shape(&read("- -")), blocks(&[(kinds::BULLETED, "-")]));
    assert_eq!(shape(&read("-*-")), blocks(&[(kinds::PARAGRAPH, "-*-")]));
    assert_eq!(shape(&read("- - x")), blocks(&[(kinds::BULLETED, "- x")]));
}

#[test]
fn text_that_would_write_a_divider_reads_back_as_written() {
    let registry = Arc::new(standard_registry());
    for kind in [kinds::BULLETED, kinds::PARAGRAPH, kinds::QUOTE, kinds::HEADING] {
        for text in ["--", "- -", "---", "* *", "_ _", "-  -"] {
            let mut doc = Document::new(registry.clone());
            let block = BlockDraft::new(BlockId(1), kind).text(InlineText::plain(text));
            doc.apply(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
            let written = to_markdown(&doc);
            assert_eq!(shape(&read(&written)), shape(&doc), "{kind} {text:?} wrote {written:?}");
        }
    }
}

#[test]
fn a_bullet_starting_with_a_space_keeps_its_dashes_without_a_backslash() {
    let registry = Arc::new(standard_registry());
    // The reader trims an item's text, so the leading space goes; the
    // dashes come back as written, with no stray backslash.
    for (text, back) in [(" - -", "- -"), ("  ---", "---")] {
        let mut doc = Document::new(registry.clone());
        let block = BlockDraft::new(BlockId(1), kinds::BULLETED).text(InlineText::plain(text));
        doc.apply(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
        let written = to_markdown(&doc);
        assert_eq!(shape(&read(&written)), blocks(&[(kinds::BULLETED, back)]), "wrote {written:?}");
    }
}
