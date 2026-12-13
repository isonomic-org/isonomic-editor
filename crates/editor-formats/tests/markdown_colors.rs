// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Colors through Markdown: a highlight in the default color is
//! `==text==`; a named highlight and a text color are tags that carry
//! the color's name, read back as the same marks.

mod common;

use common::registry;
use editor_formats::{from_markdown, to_markdown};
use editor_model::{
    BlockDraft, BlockId, Content, DEFAULT_HIGHLIGHT, Document, InlineText, Op, SeqIds, kinds,
};

fn read_md(markdown: &str) -> Document {
    from_markdown(markdown, registry(), &mut SeqIds::new(10))
}

fn paragraph(text: InlineText) -> Document {
    let mut doc = Document::new(registry());
    let mut block = BlockDraft::new(BlockId(1), kinds::PARAGRAPH);
    block.text.append(&text);
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block }).expect("inserts");
    doc
}

fn first_text(doc: &Document) -> InlineText {
    let id = doc.root()[0];
    let Content::Inline(text) = &doc.get(id).expect("a block").content else {
        panic!("inline text")
    };
    text.clone()
}

/// Each run's text with its highlight and color.
fn colored(markdown: &str) -> Vec<(String, Option<String>, Option<String>)> {
    let text = first_text(&read_md(markdown));
    text.spans()
        .map(|(span, run)| {
            (text.text()[span].to_owned(), run.marks.highlight.clone(), run.marks.color.clone())
        })
        .collect()
}

fn round_trip(markdown: &str) {
    assert_eq!(to_markdown(&read_md(markdown)), markdown, "{markdown:?} writes back the same");
}

#[test]
fn colors_are_read_from_their_tags() {
    let some = |name: &str| Some(name.to_owned());
    assert_eq!(
        colored("a <span data-color=\"red\">b</span> <mark data-color=\"blue\">c</mark> ==d==\n"),
        vec![
            ("a ".into(), None, None),
            ("b".into(), None, some("red")),
            (" ".into(), None, None),
            ("c".into(), some("blue"), None),
            (" ".into(), None, None),
            ("d".into(), some(DEFAULT_HIGHLIGHT), None),
        ]
    );
    // Both on one stretch, inside other marks.
    let both = "**<mark data-color=\"yellow\"><span data-color=\"green\">x</span></mark>**\n";
    let text = first_text(&read_md(both));
    let run = &text.runs()[0];
    assert!(run.marks.bold);
    assert_eq!(run.marks.highlight.as_deref(), Some("yellow"));
    assert_eq!(run.marks.color.as_deref(), Some("green"));
}

#[test]
fn colored_text_writes_back_as_it_was_read() {
    for markdown in [
        "a <span data-color=\"red\">b</span> c\n",
        "<mark data-color=\"blue\">c</mark> and ==d==\n",
        "**<mark data-color=\"yellow\"><span data-color=\"green\">x</span></mark>**\n",
        "[<span data-color=\"magenta\">link</span>](https://example.com)\n",
        "<span data-color=\"cyan\">a *b* c</span>\n",
    ] {
        round_trip(markdown);
    }
}

#[test]
fn what_is_not_a_color_tag_is_text() {
    for (markdown, text) in [
        ("<span data-color=\"Red\">a</span>", "<span data-color=\"Red\">a</span>"),
        ("<span data-color=\"\">a</span>", "<span data-color=\"\">a</span>"),
        ("<span data-color=\"red\">a", "<span data-color=\"red\">a"),
        ("<span style=\"color:red\">a</span>", "<span style=\"color:red\">a</span>"),
        ("<span data-color=\"red\" >a</span>", "<span data-color=\"red\" >a</span>"),
        ("`<span data-color=\"red\">a</span>`", "<span data-color=\"red\">a</span>"),
        ("\\<span data-color=\"red\">a</span>", "<span data-color=\"red\">a</span>"),
    ] {
        let read = colored(markdown);
        let joined: String = read.iter().map(|(t, ..)| t.as_str()).collect();
        assert_eq!(joined, text, "{markdown:?}");
        assert!(read.iter().all(|(_, h, c)| h.is_none() && c.is_none()), "{markdown:?}");
    }
    // A closer escaped or inside code does not close.
    let read = colored("<span data-color=\"red\">a `</span>` b</span>");
    assert_eq!(read.iter().map(|(t, ..)| t.as_str()).collect::<String>(), "a </span> b");
    assert!(read.iter().all(|(_, _, c)| c.as_deref() == Some("red")));
}

#[test]
fn a_name_that_is_not_written_drops_the_color_but_keeps_the_text() {
    use editor_model::{Mark, Marks};
    for name in ["Red", "a\"b", "", &"x".repeat(33), "red>"] {
        let marks = Marks::default().with(Mark::Color(name.into()));
        let highlight = Marks::default().with(Mark::Highlight(name.into()));
        for (marks, want) in [(marks, "word\n"), (highlight, "==word==\n")] {
            let doc = paragraph(InlineText::styled("word", marks));
            assert_eq!(to_markdown(&doc), want, "{name:?}");
        }
    }
}
