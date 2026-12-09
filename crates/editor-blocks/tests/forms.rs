// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An app's readable forms (B25): readable Markdown through the type's
//! form, lossless Markdown unchanged; HTML through the allow-list, or a
//! `div` naming the type; plain text. A form that panics or gives too
//! much is replaced by the default one.

use std::sync::Arc;

use editor_blocks::{BlockSpec, Specs};
use editor_formats::{
    FormSet, Forms, MOST_FORM_BYTES, MarkdownMode, sanitize_html, to_html_with, to_markdown,
    to_markdown_with, to_plain_text_with,
};
use editor_model::*;

const POLL: &str = "acme.poll";

#[derive(Clone, Copy)]
enum Gives {
    Form,
    Panic,
    TooMuch,
}

struct PollForms(Gives);

impl Forms for PollForms {
    fn markdown(&self, block: BlockRef<'_>) -> Option<String> {
        let question = block.prop("question")?.as_text()?.to_owned();
        match self.0 {
            Gives::Form => Some(format!("**Poll:** {question}\n- yes\n- no")),
            Gives::Panic => panic!("the form fails on purpose"),
            Gives::TooMuch => Some("x".repeat(MOST_FORM_BYTES + 1)),
        }
    }

    fn html(&self, _: BlockRef<'_>) -> Option<String> {
        Some(
            "<p onclick=\"steal()\">Vote</p><script>alert(1)</script>\
             <a href=\"javascript:alert(1)\">bad</a> <a href='https://example.org' onmouseover=x>ok</a>"
                .into(),
        )
    }

    fn plain(&self, block: BlockRef<'_>) -> Option<String> {
        Some(format!("Poll: {}", block.prop("question")?.as_text()?))
    }
}

struct Poll(Gives);

impl BlockSpec for Poll {
    fn name(&self) -> &'static str {
        POLL
    }

    fn schema(&self) -> BlockSchema {
        let question = PropDef::new("question", PropType::Text, PropValue::Text(String::new()));
        BlockSchema::new(POLL, ContentKind::None, ChildPolicy::Any).prop(question)
    }

    fn forms(&self) -> Option<Arc<dyn Forms>> {
        Some(Arc::new(PollForms(self.0)))
    }
}

/// A paragraph, then a poll with a child paragraph, and the forms.
fn doc(gives: Gives) -> (Document, FormSet) {
    let specs = Specs::with(vec![Box::new(Poll(gives))]).unwrap();
    let mut doc = Document::new(specs.registry());
    let poll = BlockDraft::new(BlockId(2), POLL).prop("question", "Lunch?");
    let child = BlockDraft::new(BlockId(3), kinds::PARAGRAPH).text(InlineText::plain("why"));
    let first = BlockDraft::new(BlockId(1), kinds::PARAGRAPH).text(InlineText::plain("intro"));
    for (parent, index, block) in [(None, 0, first), (None, 1, poll), (Some(BlockId(2)), 0, child)]
    {
        doc.apply(&Op::InsertBlock { parent, index, block }).unwrap();
    }
    (doc, specs.forms().clone())
}

#[test]
fn readable_markdown_takes_the_form_and_lossless_markdown_does_not() {
    let (doc, forms) = doc(Gives::Form);
    let readable = to_markdown_with(&doc, MarkdownMode::Readable, &forms);
    assert_eq!(readable, "intro\n\n**Poll:** Lunch?\n- yes\n- no\n\n  why\n");
    let lossless = to_markdown_with(&doc, MarkdownMode::Lossless, &forms);
    assert_eq!(lossless, to_markdown(&doc));
    assert!(lossless.contains("```isonomic:acme.poll"));
}

#[test]
fn a_form_that_panics_or_gives_too_much_is_the_default() {
    for gives in [Gives::Panic, Gives::TooMuch] {
        let (doc, forms) = doc(gives);
        let readable = to_markdown_with(&doc, MarkdownMode::Readable, &forms);
        assert_eq!(readable, to_markdown(&doc));
    }
}

#[test]
fn html_forms_pass_the_allow_list() {
    let (doc, forms) = doc(Gives::Form);
    let html = to_html_with(&doc, &forms);
    assert_eq!(
        html,
        "<p>intro</p>\n<p>Vote</p><a>bad</a> <a href=\"https://example.org\">ok</a>\n<p>why</p>\n"
    );
    // Without forms, a div naming the type, its children after it.
    let html = to_html_with(&doc, &FormSet::default());
    assert_eq!(html, "<p>intro</p>\n<div data-block-type=\"acme.poll\"></div>\n<p>why</p>\n");
}

#[test]
fn plain_text_takes_the_form() {
    let (doc, forms) = doc(Gives::Form);
    assert_eq!(to_plain_text_with(&doc, &forms), "intro\nPoll: Lunch?\n  why\n");
}

#[test]
fn the_allow_list_keeps_no_script_and_no_attribute_but_a_safe_link() {
    let cases = [
        ("<b>bold</b> & <i>it</i>", "<b>bold</b> &amp; <i>it</i>"),
        ("<img src=x onerror=alert(1)>text", "text"),
        ("<script>alert('<b>')</script>after", "after"),
        ("<STYLE>p{}</STYLE><P CLASS=x>a</P>", "<p>a</p>"),
        ("<!-- <script>x</script> -->c", "c"),
        (
            "<a href=\"https://ok.org/?a=1&b=2\" title=\"t\">l</a>",
            "<a href=\"https://ok.org/?a=1&amp;b=2\">l</a>",
        ),
        ("<a href=' javascript:x'>l</a>", "<a>l</a>"),
        ("<a href=\"data:text/html,x\">l</a>", "<a>l</a>"),
        ("<p title=\"a>b\" onclick=\"x\">q</p>", "<p>q</p>"),
        ("1 < 2 and 3 > 2", "1 &lt; 2 and 3 &gt; 2"),
        ("unclosed <b", "unclosed &lt;b"),
        ("&amp; &#65; &lt; &bogus", "&amp; &#65; &lt; &amp;bogus"),
        ("<iframe src=x>inside</iframe>out", "out"),
        ("<svg><script>x</script></svg>s", "s"),
        // Balanced: closes only what it opened, and all of it at the end.
        ("</div></li></ul>after", "after"),
        ("<b>open <a href=https://x>tail", "<b>open <a href=\"https://x\">tail</a></b>"),
        ("<ul><li>a</ul>b", "<ul><li>a</li></ul>b"),
        ("<a href='https://a'>x<a href='https://b'>y</a>", "<a href=\"https://a\">xy</a>"),
        ("<p>a<br>b<hr></p>", "<p>a<br>b<hr></p>"),
        // Attributes read in order, an unquoted address to its end.
        ("<a href=https://e.com/path>t</a>", "<a href=\"https://e.com/path\">t</a>"),
        ("<a href=https://x onclick=y>t</a>", "<a href=\"https://x\">t</a>"),
        ("<a title=' href=javascript:x' href=https://ok>t</a>", "<a href=\"https://ok\">t</a>"),
        ("<!-->x<b>y</b>", "x<b>y</b>"),
        ("<!--->x", "x"),
    ];
    for (input, expected) in cases {
        assert_eq!(sanitize_html(input), expected, "{input}");
    }
}

#[test]
fn a_long_tag_takes_no_longer_than_its_length() {
    // Each attribute is read once: a huge tag of near misses is quick.
    let tag = format!("<a{}>x</a>", " xhref".repeat(200_000));
    assert_eq!(sanitize_html(&tag), "<a>x</a>");
}

#[test]
fn closers_and_links_never_search_the_open_tags_in_vain() {
    // Deep nesting with closers and links that match nothing: linear.
    let deep = "<b>".repeat(100_000);
    let closers = format!("{deep}{}", "</i>".repeat(100_000));
    assert_eq!(sanitize_html(&closers), format!("{deep}{}", "</b>".repeat(100_000)));
    let links = format!("{deep}<a href=https://x>{}", "<a>".repeat(100_000));
    assert!(sanitize_html(&links).ends_with(&format!("</a>{}", "</b>".repeat(100_000))));
}

#[test]
fn names_and_addresses_hold_no_odd_characters() {
    assert_eq!(sanitize_html("<a\u{e9} href=https://x>t</a\u{e9}>"), "t");
    assert_eq!(sanitize_html("<a href=https://x\u{0}onclick>t</a>"), "<a>t</a>");
    assert_eq!(
        sanitize_html("<a href='https://x/?a=1&amp;b=2'>t</a>"),
        "<a href=\"https://x/?a=1&amp;b=2\">t</a>"
    );
}

#[test]
fn a_form_that_gives_only_blank_text_is_the_default() {
    struct Blank;
    impl Forms for Blank {
        fn plain(&self, _: BlockRef<'_>) -> Option<String> {
            Some("  \n".into())
        }
    }
    struct BlankPoll;
    impl BlockSpec for BlankPoll {
        fn name(&self) -> &'static str {
            POLL
        }
        fn schema(&self) -> BlockSchema {
            BlockSchema::new(POLL, ContentKind::Inline, ChildPolicy::Any)
        }
        fn forms(&self) -> Option<Arc<dyn Forms>> {
            Some(Arc::new(Blank))
        }
    }
    let specs = Specs::with(vec![Box::new(BlankPoll)]).unwrap();
    let mut doc = Document::new(specs.registry());
    let block = BlockDraft::new(BlockId(1), POLL).text(InlineText::plain("kept"));
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
    assert_eq!(to_plain_text_with(&doc, specs.forms()), "kept\n");
}

#[test]
fn the_allow_list_never_leaves_a_script_open_on_odd_input() {
    let pieces =
        ["<", ">", "\"", "'", "script", "/", "a href=", "javascript:", "on", "=", " ", "x"];
    // Every string of up to four pieces: deterministic, no randomness.
    let mut inputs = vec![String::new()];
    for _ in 0..4 {
        let mut next = Vec::new();
        for input in &inputs {
            for piece in pieces {
                next.push(format!("{input}{piece}"));
            }
        }
        inputs.extend(next.clone());
        inputs = inputs.into_iter().take(30_000).collect();
    }
    for input in inputs {
        let out = sanitize_html(&input);
        // Every `<` left is a tag the allow-list wrote: bare, or a link
        // with nothing but a safe address.
        for tag in out.split('<').skip(1) {
            let tag = &tag[..tag.find('>').unwrap_or(tag.len())];
            let bare = tag.trim_start_matches('/').chars().all(|c| c.is_ascii_alphanumeric());
            let link = tag.strip_prefix("a href=\"").is_some_and(|rest| {
                ["https://", "http://", "mailto:"].iter().any(|s| rest.starts_with(s))
            });
            assert!(bare || link, "{input:?} -> {out:?}");
            assert!(!tag.eq_ignore_ascii_case("script"), "{input:?} -> {out:?}");
        }
    }
}
