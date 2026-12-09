// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Markdown reader at its edges: fences, deep and ragged lists,
//! unpaired delimiters, non-ASCII text and the document limits.

use std::sync::Arc;

use editor_blocks::standard_registry;
use editor_formats::*;
use editor_model::*;

fn read(text: &str) -> Document {
    from_markdown(text, Arc::new(standard_registry()), &mut SeqIds::new(7))
}

fn block(doc: &Document, index: usize) -> &Block {
    doc.get(doc.flat()[index]).unwrap()
}

fn text_of(doc: &Document, index: usize) -> String {
    block(doc, index).content.text().to_owned()
}

/// Reading, writing and reading again gives the same document, and
/// the second writing gives the same Markdown.
fn assert_stable(source: &str) {
    let first = read(source);
    let written = to_markdown(&first);
    let second = read(&written);
    assert_eq!(to_json_string(&first), to_json_string(&second), "{source:?} wrote {written:?}");
    assert_eq!(to_markdown(&second), written, "{source:?}");
}

#[test]
fn an_unclosed_fence_takes_the_rest_of_the_document() {
    let doc = read("before\n\n```rust\nfn main() {}\n# not a heading\n- not a list\n\n");
    assert_eq!(doc.len(), 2);
    let code = block(&doc, 1);
    assert!(code.kind.is(kinds::CODE));
    assert_eq!(code.content.text(), "fn main() {}\n# not a heading\n- not a list\n");
    assert_eq!(code.props.get("language"), Some(&PropValue::from("rust")));
    assert_stable("before\n\n```rust\nfn main() {}\n# not a heading\n- not a list\n\n");

    let empty = read("```");
    assert_eq!(empty.len(), 1);
    assert_eq!(text_of(&empty, 0), "");
    assert_eq!(block(&empty, 0).props.get("language"), None);
    assert_stable("```");
    assert_stable("```\n");
}

#[test]
fn a_fence_closes_only_on_its_own_length_and_keeps_inner_fences() {
    let source = "````md\n```\ninner\n```\n`````\n````\n\nafter\n";
    let doc = read(source);
    assert_eq!(doc.len(), 2);
    assert_eq!(text_of(&doc, 0), "```\ninner\n```\n`````");
    assert_eq!(text_of(&doc, 1), "after");
    // The writer picks a fence longer than any run of ticks inside.
    assert!(to_markdown(&doc).starts_with("``````md\n"));
    assert_stable(source);
}

#[test]
fn an_indented_fence_loses_its_indent_and_no_more() {
    let doc = read("  ``` py \n  a\n    b\n\n  ```\ntail");
    assert_eq!(text_of(&doc, 0), "a\n  b\n");
    assert_eq!(block(&doc, 0).props.get("language"), Some(&PropValue::from("py")));
    assert_eq!(text_of(&doc, 1), "tail");
    // A two-byte character across the end of the indent is not split.
    let doc = read("  ```\n \u{e9}x\n  ```");
    assert_eq!(text_of(&doc, 0), "\u{e9}x");
}

#[test]
fn a_fence_ends_a_paragraph_a_quote_and_a_list() {
    let doc = read(
        "para\n```\ncode\n```\n> quote\n```\nmore\n```\n- item\n```\nlast\n```\n  - not nested",
    );
    let kinds_seen: Vec<&str> =
        doc.flat().iter().map(|id| doc.get(*id).unwrap().kind.as_str()).collect();
    assert_eq!(
        kinds_seen,
        [
            kinds::PARAGRAPH,
            kinds::CODE,
            kinds::QUOTE,
            kinds::CODE,
            kinds::BULLETED,
            kinds::CODE,
            kinds::BULLETED
        ]
    );
    assert_eq!(doc.root().len(), 7);
}

const TAGGED: &str = "```isonomic:acme.poll\n{\"children\":[{\"children\":[],\"content\":{\"text\":\"inside\"},\"id\":\"00000000000000090000000000000002\",\"props\":{},\"tunes\":{},\"type\":\"paragraph\"}],\"content\":{\"text\":\"\"},\"id\":\"00000000000000090000000000000001\",\"props\":{\"question\":\"Why?\"},\"tunes\":{},\"type\":\"acme.poll\"}\n```\n";

#[test]
fn a_tagged_fence_keeps_ids_and_a_repeated_one_gets_fresh_ids() {
    let doc = read(TAGGED);
    assert_eq!(doc.len(), 2);
    let poll = block(&doc, 0);
    assert_eq!(poll.id.to_string(), "00000000000000090000000000000001");
    assert_eq!(poll.kind.as_str(), "acme.poll");
    assert_eq!(doc.parent(doc.flat()[1]), Some(poll.id));
    assert_eq!(to_markdown(&doc), TAGGED);

    let twice = read(&format!("{TAGGED}\n{TAGGED}"));
    assert_eq!(twice.len(), 4);
    let ids = twice.flat();
    assert_eq!(twice.root().len(), 2);
    assert_eq!(twice.parent(ids[3]), Some(ids[2]));
    assert_eq!(text_of(&twice, 3), "inside");
    assert_stable(&format!("{TAGGED}\n{TAGGED}"));
}

#[test]
fn a_tagged_fence_with_an_unusable_block_does_not_stop_the_reader() {
    for body in [
        "{}",
        "[]",
        "null",
        "{\"id\":\"zz\",\"type\":\"x\"}",
        "{\"id\":\"00000000000000090000000000000001\"}",
    ] {
        let doc = read(&format!("a\n\n```isonomic:x\n{body}\n```\n\nb"));
        assert_eq!(text_of(&doc, 0), "a", "{body}");
        assert_eq!(text_of(&doc, doc.len() - 1), "b", "{body}");
    }
}

#[test]
fn a_list_deeper_than_the_limit_is_lifted_to_the_limit() {
    let mut source = String::new();
    for level in 0..40 {
        source.push_str(&format!("{}- item {level}\n", "  ".repeat(level)));
    }
    source.push_str("- tail\n");
    let doc = read(&source);
    let depth = Limits::default().depth;
    assert_eq!(doc.len(), 41, "no item is dropped");
    assert_eq!(doc.flat().iter().map(|id| doc.depth(*id)).max(), Some(depth));
    assert_eq!(doc.root().len(), 2);
    assert_eq!(text_of(&doc, 40), "tail");
    // The items past the limit follow the deepest allowed one, in order.
    let ids = doc.flat();
    let parent = doc.parent(ids[depth - 1]);
    for (index, id) in ids.iter().enumerate().take(40).skip(depth - 1) {
        assert_eq!(doc.parent(*id), parent, "item {index}");
        assert_eq!(text_of(&doc, index), format!("item {index}"));
    }
    assert_stable(&source);
    // Under a lower limit as well.
    for limit in [1, 2, 5] {
        let limits = Limits { depth: limit, ..Limits::default() };
        let registry = Arc::new(standard_registry());
        let doc =
            from_markdown_with_limits(&source, registry, &mut SeqIds::new(7), limits).unwrap().doc;
        assert_eq!(doc.len(), 41, "limit {limit}");
        assert_eq!(doc.flat().iter().map(|id| doc.depth(*id)).max(), Some(limit));
    }
}

#[test]
fn ragged_list_indents_attach_to_the_nearest_shallower_item() {
    let doc = read("   - a\n         - b\n     - c\n - d\n- e\n\n\n  1. f\n  - [X] g\n");
    let ids = doc.flat();
    let parent = |index: usize| doc.parent(ids[index]);
    assert_eq!(parent(0), None);
    assert_eq!(parent(1), Some(ids[0]));
    assert_eq!(parent(2), Some(ids[0]));
    assert_eq!(parent(3), None);
    assert_eq!(parent(4), None);
    // Blank lines do not end a list.
    assert_eq!(parent(5), Some(ids[4]));
    assert_eq!(parent(6), Some(ids[4]));
    assert!(block(&doc, 5).kind.is(kinds::NUMBERED));
    assert_eq!(block(&doc, 6).props.get("checked"), Some(&PropValue::Bool(true)));
    assert_eq!(to_markdown(&doc), "- a\n  - b\n  - c\n- d\n- e\n  1. f\n  - [x] g\n");
    assert_stable("   - a\n         - b\n     - c\n - d\n- e\n\n\n  1. f\n  - [X] g\n");
}

#[test]
fn lines_that_only_look_like_list_items_are_paragraphs() {
    for source in ["-a", "1.a", "1) a", "1234567890. a", "- [x]done"] {
        let doc = read(source);
        assert_eq!(doc.len(), 1, "{source}");
        if source != "- [x]done" {
            assert!(block(&doc, 0).kind.is(kinds::PARAGRAPH), "{source}");
            assert_eq!(text_of(&doc, 0), source);
        }
    }
    let doc = read("- [x]done");
    assert!(block(&doc, 0).kind.is(kinds::BULLETED));
    assert_eq!(text_of(&doc, 0), "[x]done");
    let doc = read("999999999. nine digits");
    assert!(block(&doc, 0).kind.is(kinds::NUMBERED));
}

#[test]
fn a_delimiter_with_no_partner_is_literal() {
    for source in [
        "2 * 3 * 4",
        "a ** b ** c",
        "**",
        "~~",
        "==",
        "==a",
        "<u>a",
        "a</u>",
        "[x](",
        "[x]",
        "](u)",
        "`",
        "a*",
        "_",
        "__a",
        "~~a",
        "a\\",
        "#tag",
    ] {
        let doc = read(source);
        assert_eq!(doc.len(), 1, "{source}");
        let only = block(&doc, 0);
        assert_eq!(only.content, Content::Inline(InlineText::plain(source)), "{source}");
        assert_stable(source);
    }
}

#[test]
fn escapes_keep_delimiters_literal_and_survive_a_round_trip() {
    let source =
        "\\*a\\* \\_b\\_ \\~\\~c\\~\\~ \\<u>d\\</u> \\=\\=e\\=\\= \\[f\\](g) \\`h\\` \\\\ \\x";
    let doc = read(source);
    assert_eq!(
        block(&doc, 0).content,
        Content::Inline(InlineText::plain("*a* _b_ ~~c~~ <u>d</u> ==e== [f](g) `h` \\ \\x"))
    );
    assert_stable(source);
    // An escaped closer does not close; the next one does.
    let doc = read("**a\\** b**");
    let mut expected = InlineText::new();
    expected.append(&InlineText::styled("a** b", Marks::default().with(Mark::Bold)));
    assert_eq!(block(&doc, 0).content, Content::Inline(expected));
    assert_stable("**a\\** b**");
}

#[test]
fn marks_on_non_ascii_text_sit_on_whole_characters() {
    let source = "\u{e9}**\u{fc}**\u{f1} *\u{65e5}\u{672c}* `\u{e4}` ~~e\u{301}~~ [\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}](https://example.org/\u{e9}) ==\u{1f600}== <u>\u{df}</u>";
    let doc = read(source);
    let Content::Inline(text) = &block(&doc, 0).content else { panic!("inline text") };
    assert_eq!(
        text.text(),
        "\u{e9}\u{fc}\u{f1} \u{65e5}\u{672c} \u{e4} e\u{301} \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} \u{1f600} \u{df}"
    );
    let mut marked = Vec::new();
    for (span, run) in text.spans() {
        assert!(text.text().is_char_boundary(span.start) && text.text().is_char_boundary(span.end));
        assert!(text.is_boundary(span.start) && text.is_boundary(span.end));
        if run.marks != Marks::default() {
            marked.push(&text.text()[span]);
        }
    }
    assert_eq!(
        marked,
        [
            "\u{fc}",
            "\u{65e5}\u{672c}",
            "\u{e4}",
            "e\u{301}",
            "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
            "\u{1f600}",
            "\u{df}"
        ]
    );
    assert_eq!(to_markdown(&doc), format!("{source}\n"));
    assert_stable(source);
}

#[test]
fn a_link_address_keeps_a_closing_parenthesis() {
    let source = "[a\\]b](<https://example.org/x_(y)?q=1>) c";
    let doc = read(source);
    let Content::Inline(text) = &block(&doc, 0).content else { panic!("inline text") };
    assert_eq!(text.text(), "a]b c");
    assert_eq!(text.marks_at(1).link.as_deref(), Some("https://example.org/x_(y)?q=1"));
    assert_eq!(text.marks_at(5).link, None);
    assert_eq!(to_markdown(&doc), format!("{source}\n"));
    assert_stable(source);
    // An escaped parenthesis reads as one; an encoded one stays encoded.
    let doc = read("[a](https://example.org/x_\\(y\\)%29)");
    let Content::Inline(text) = &block(&doc, 0).content else { panic!("inline text") };
    assert_eq!(text.runs()[0].marks.link.as_deref(), Some("https://example.org/x_(y)%29"));
}

#[test]
fn quotes_keep_their_lines_and_end_at_the_first_other_line() {
    let doc = read(">a\n>\n> **b\n> c**\nplain\n> - not a list\n> # not a heading");
    assert_eq!(doc.len(), 3);
    assert_eq!(text_of(&doc, 0), "a\n\nb\nc");
    assert_eq!(text_of(&doc, 1), "plain");
    assert_eq!(text_of(&doc, 2), "- not a list\n# not a heading");
    assert!(block(&doc, 2).kind.is(kinds::QUOTE));
    assert_stable(">a\n>\n> **b\n> c**\nplain\n> - not a list\n> # not a heading");
}

#[test]
fn headings_clamp_their_level_and_need_a_space() {
    let doc = read("# one\n## two\n### three\n####### seven\n#none\n\n#\n");
    let level = |index: usize| block(&doc, index).props.get("level").cloned();
    assert_eq!(level(0), Some(PropValue::Int(1)));
    assert_eq!(level(1), Some(PropValue::Int(2)));
    assert_eq!(level(2), Some(PropValue::Int(3)));
    assert_eq!(level(3), Some(PropValue::Int(3)));
    assert_eq!(text_of(&doc, 3), "seven");
    assert!(block(&doc, 4).kind.is(kinds::PARAGRAPH));
    assert_eq!(text_of(&doc, 4), "#none");
    assert!(block(&doc, 5).kind.is(kinds::HEADING));
    assert_eq!(text_of(&doc, 5), "");
    assert_stable("# one\n## two\n### three\n####### seven\n#none\n\n#\n");
}

#[test]
fn line_endings_and_blank_input_are_accepted() {
    assert!(read("").is_empty());
    assert!(read("\n\n  \n\t\n").is_empty());
    assert_eq!(to_markdown(&read("")), "\n");
    let unix = read("# T\n\n- a\n  - b\n\n```\nx\n```\n\nend\n");
    let windows = read("# T\r\n\r\n- a\r\n  - b\r\n\r\n```\r\nx\r\n```\r\n\r\nend\r\n");
    assert_eq!(to_json_string(&unix), to_json_string(&windows));
    assert_eq!(read("a\nb\n   c").len(), 1);
    assert_eq!(text_of(&read("a\nb\n   c"), 0), "a b c");
}

#[test]
fn the_text_limit_cuts_the_block_and_keeps_its_neighbours() {
    let limits = Limits::default();
    let fits = "x".repeat(limits.text_bytes);
    let doc = read(&format!("- a\n\n{fits}\n\nb"));
    assert_eq!(doc.len(), 3);
    assert_eq!(text_of(&doc, 1).len(), limits.text_bytes);
    let doc = read(&format!("- a\n\n{fits}x\n\nb"));
    assert_eq!(doc.len(), 3);
    assert_eq!(text_of(&doc, 1), fits);
    assert_eq!(text_of(&doc, 2), "b");
    let doc = read(&format!("```\n{fits}x\n```\n\nb"));
    assert_eq!(doc.len(), 2);
    assert_eq!(text_of(&doc, 0), fits);
}

#[test]
fn the_block_limit_keeps_the_first_blocks() {
    let limit = Limits::default().blocks;
    let mut source = String::new();
    for index in 0..limit + 25 {
        source.push_str(&format!("- {index}\n"));
    }
    let doc = read(&source);
    assert_eq!(doc.len(), limit);
    assert_eq!(text_of(&doc, limit - 1), (limit - 1).to_string());
}

#[test]
fn the_same_input_reads_to_the_same_document_every_time() {
    let source = "# T\n\n- a\n  - [ ] b\n\n> q\n\n```x\ny\n```\n\n**z** [l](u)\n";
    let first = read(source);
    for _ in 0..3 {
        assert_eq!(to_json_string(&read(source)), to_json_string(&first));
    }
    // A second reader on the same ID source continues its sequence.
    let mut ids = SeqIds::new(7);
    let registry = Arc::new(standard_registry());
    let one = from_markdown("a\n\nb", registry.clone(), &mut ids);
    let two = from_markdown("c\n\nd", registry, &mut ids);
    assert!(two.flat().iter().all(|id| !one.contains(*id)));
}

#[test]
fn generated_input_never_panics_and_always_reads_back() {
    let tokens = [
        "*",
        "**",
        "_",
        "__",
        "~~",
        "==",
        "<u>",
        "</u>",
        "`",
        "[",
        "](",
        ")",
        "\\",
        " ",
        "a",
        "\u{e9}",
        "\u{65e5}",
        "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
        "\n",
        "\n\n",
        "- ",
        "  ",
        "1. ",
        "> ",
        "# ",
        "```",
        "---",
        "- [ ] ",
        "\t",
        "isonomic:",
        "{",
        "}",
        "\"",
        "%29",
        "e\u{301}",
        "\r\n",
        "\u{fffc}",
    ];
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let registry = Arc::new(standard_registry());
    for _ in 0..3000 {
        let len = (next() % 14) as usize + 1;
        let source: String =
            (0..len).map(|_| tokens[(next() % tokens.len() as u64) as usize]).collect();
        let doc = read(&source);
        for id in doc.flat() {
            assert!(doc.depth(id) <= Limits::default().depth);
        }
        let json = to_json_string(&doc);
        let back = from_json(&json, registry.clone(), Limits::default()).unwrap();
        assert_eq!(to_json_string(&back), json, "{source:?}");
        let again = read(&to_markdown(&doc));
        let _ = (to_markdown(&again), to_html(&again), to_plain_text(&again));
    }
}
