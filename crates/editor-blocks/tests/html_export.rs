// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! HTML export: escaping, link targets, lists, unknown blocks and
//! atoms, and the tag every standard block is written with.

use std::sync::Arc;

use editor_blocks::standard_registry;
use editor_formats::{from_json, to_html, to_json_string};
use editor_model::*;

/// A document under construction: blocks get the next free ID.
struct Build {
    doc: Document,
    next: u128,
}

impl Build {
    fn new() -> Self {
        Self::with(Document::new(Arc::new(standard_registry())))
    }

    fn with(doc: Document) -> Self {
        Self { doc, next: 1 }
    }

    fn draft(&mut self, parent: Option<BlockId>, kind: &str, edit: fn(BlockDraft) -> BlockDraft) {
        let _ = self.add(parent, edit(BlockDraft::new(BlockId(self.next), kind)));
    }

    fn add(&mut self, parent: Option<BlockId>, block: BlockDraft) -> BlockId {
        let id = BlockId(self.next);
        self.next += 1;
        let index = self.doc.children(parent).len();
        let block = BlockDraft { id, ..block };
        self.doc.apply(&Op::InsertBlock { parent, index, block }).expect("the block is accepted");
        id
    }

    fn block(&mut self, parent: Option<BlockId>, kind: &str, text: InlineText) -> BlockId {
        self.add(parent, BlockDraft::new(BlockId(0), kind).text(text))
    }

    fn plain(&mut self, parent: Option<BlockId>, kind: &str, text: &str) -> BlockId {
        self.block(parent, kind, InlineText::plain(text))
    }

    fn html(&self) -> String {
        to_html(&self.doc)
    }
}

fn one(kind: &str, text: InlineText) -> String {
    let mut b = Build::new();
    b.block(None, kind, text);
    b.html()
}

fn linked(url: &str) -> String {
    let marks = Marks::default().with(Mark::new(MarkKind::Link, Some(url)));
    one(kinds::PARAGRAPH, InlineText::styled("label", marks))
}

/// Every tag opened is closed in order; `hr` and `input` stand alone.
/// Text may not hold a raw `<`, so every `<` starts a tag.
fn assert_balanced(html: &str) {
    let mut open: Vec<&str> = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        let end = at + rest[at..].find('>').expect("a tag is closed");
        let tag = &rest[at + 1..end];
        rest = &rest[end + 1..];
        let name = tag.trim_start_matches('/').split(' ').next().unwrap_or_default();
        assert!(!name.is_empty() && name.chars().all(|ch| ch.is_ascii_alphanumeric()), "{tag}");
        if tag.starts_with('/') {
            assert_eq!(open.pop(), Some(name), "closed out of order in {html}");
        } else if !matches!(name, "hr" | "br" | "input") {
            open.push(name);
        }
    }
    assert!(open.is_empty(), "left open: {open:?}");
}

#[test]
fn an_empty_document_is_empty_html() {
    assert_eq!(Build::new().html(), "");
    assert_eq!(one(kinds::PARAGRAPH, InlineText::new()), "<p></p>\n");
}

#[test]
fn text_is_escaped_once_wherever_it_appears() {
    let nasty = "</p><script>alert(\"1\")</script> &amp; 'q' & <!-- -->";
    let escaped = "&lt;/p&gt;&lt;script&gt;alert(&quot;1&quot;)&lt;/script&gt; &amp;amp; 'q' &amp; &lt;!-- --&gt;";
    for (kind, open, close) in [
        (kinds::PARAGRAPH, "<p>", "</p>"),
        (kinds::HEADING, "<h1>", "</h1>"),
        (kinds::QUOTE, "<blockquote>", "</blockquote>"),
        (kinds::CODE, "<pre><code>", "</code></pre>"),
        (kinds::BULLETED, "<ul>\n<li>", "</li>\n</ul>"),
        (kinds::NUMBERED, "<ol>\n<li>", "</li>\n</ol>"),
        (kinds::CALLOUT, "<p>", "</p>"),
        (kinds::TOGGLE, "<p>", "</p>"),
        ("acme.<b>\"poll\"", "<div data-block-type=\"acme.&lt;b&gt;&quot;poll&quot;\">", "</div>"),
    ] {
        let html = one(kind, InlineText::plain(nasty));
        assert_eq!(html, format!("{open}{escaped}{close}\n"), "{kind}");
    }
    let marks = Marks::default().with(Mark::Bold).with(Mark::Code);
    let html = one(kinds::PARAGRAPH, InlineText::styled("a<b>&", marks));
    assert_eq!(html, "<p><strong><code>a&lt;b&gt;&amp;</code></strong></p>\n");
}

#[test]
fn a_link_target_cannot_leave_its_attribute() {
    let html = linked("https://example.org/?a=1&b=\"2\"><script>x</script>'");
    assert_eq!(
        html,
        "<p><a href=\"https://example.org/?a=1&amp;b=&quot;2&quot;&gt;&lt;script&gt;x&lt;/script&gt;'\">label</a></p>\n"
    );
    assert_balanced(&html);
    let html = linked("mailto:a@example.org?subject=\" onclick=\"x");
    assert_eq!(html.matches('"').count(), 2, "only the attribute's own quotes: {html}");
    assert_eq!(linked("http://example.org"), "<p><a href=\"http://example.org\">label</a></p>\n");
}

#[test]
fn a_link_with_an_unsafe_scheme_keeps_its_text_and_loses_its_target() {
    for url in [
        "javascript:alert(1)",
        "JAVASCRIPT:alert(1)",
        " javascript:alert(1)",
        "\tjavascript:alert(1)",
        "java\nscript:alert(1)",
        "data:text/html,<script>alert(1)</script>",
        "vbscript:x",
        "file:///etc/passwd",
        "//example.org",
        "/relative",
        "https:example.org",
        "http:/example.org",
        "mailto",
        "",
        "x-https://example.org",
        "javascript:https://example.org",
    ] {
        assert_eq!(linked(url), "<p>label</p>\n", "{url:?}");
    }
}

#[test]
fn marks_nest_in_one_order_and_close_in_reverse() {
    let all = Marks::default()
        .with(Mark::Bold)
        .with(Mark::Italic)
        .with(Mark::Underline)
        .with(Mark::Strike)
        .with(Mark::Code)
        .with(Mark::new(MarkKind::Highlight, Some("yellow\"><x")))
        .with(Mark::new(MarkKind::Color, Some("red\"><x")))
        .with(Mark::new(MarkKind::Link, Some("https://example.org")));
    let mut text = InlineText::plain("a ");
    text.append(&InlineText::styled("b", all));
    text.append(&InlineText::styled(" c", Marks::default().with(Mark::Italic)));
    let html = one(kinds::PARAGRAPH, text);
    assert_eq!(
        html,
        "<p>a <a href=\"https://example.org\"><strong><em><u><s><mark><code>b</code></mark></s></u></em></strong></a><em> c</em></p>\n"
    );
    assert_balanced(&html);
}

#[test]
fn an_atom_is_written_as_its_escaped_kind_inside_its_marks() {
    let atom = |kind: &str| Atom { kind: kind.into(), attrs: Props::new() };
    let mut text = InlineText::plain("hi ");
    text.append(&InlineText::atom(atom("mention"), Marks::default().with(Mark::Bold)));
    text.append(&InlineText::atom(atom("<img src=x onerror=\"y\">&"), Marks::default()));
    text.append(&InlineText::plain("!"));
    let html = one(kinds::PARAGRAPH, text.clone());
    assert_eq!(
        html,
        "<p>hi <strong>@mention</strong>@&lt;img src=x onerror=&quot;y&quot;&gt;&amp;!</p>\n"
    );
    assert!(!html.contains(ATOM_CHAR));
    // Code is unformatted text: an atom has no place there and its
    // placeholder is not written.
    let html = one(kinds::CODE, text);
    assert!(html.starts_with("<pre><code>hi ") && !html.contains(ATOM_CHAR), "{html}");
    assert_balanced(&html);
}

#[test]
fn headings_use_their_level_and_stop_at_three() {
    let mut b = Build::new();
    b.draft(None, kinds::HEADING, |d| d.text(InlineText::plain("none")));
    b.draft(None, kinds::HEADING, |d| d.prop("level", 1_i64));
    b.draft(None, kinds::HEADING, |d| d.prop("level", 2_i64));
    b.draft(None, kinds::HEADING, |d| d.prop("level", 3_i64));
    b.draft(None, kinds::HEADING, |d| d.prop("level", 4_i64));
    b.draft(None, kinds::HEADING, |d| d.prop("level", i64::MAX));
    b.draft(None, kinds::HEADING, |d| d.prop("level", "2"));
    assert_eq!(
        b.html(),
        "<h1>none</h1>\n<h1></h1>\n<h2></h2>\n<h3></h3>\n<h3></h3>\n<h3></h3>\n<h1></h1>\n"
    );
}

#[test]
fn a_to_do_shows_its_state_and_reads_anything_else_as_open() {
    let mut b = Build::new();
    b.draft(None, kinds::TODO, |d| d.text(InlineText::plain("a")).prop("checked", true));
    b.draft(None, kinds::TODO, |d| d.text(InlineText::plain("b")).prop("checked", false));
    b.draft(None, kinds::TODO, |d| d.text(InlineText::plain("c")));
    b.draft(None, kinds::TODO, |d| d.text(InlineText::plain("d")).prop("checked", "true"));
    b.draft(None, kinds::TODO, |d| d.text(InlineText::plain("e")).prop("checked", 1_i64));
    let open = |text: &str| format!("<li><input type=\"checkbox\" disabled> {text}</li>\n");
    assert_eq!(
        b.html(),
        format!(
            "<ul>\n<li><input type=\"checkbox\" disabled checked> a</li>\n{}{}{}{}</ul>\n",
            open("b"),
            open("c"),
            open("d"),
            open("e")
        )
    );
}

#[test]
fn lists_open_and_close_where_the_kind_of_list_changes() {
    let mut b = Build::new();
    b.plain(None, kinds::NUMBERED, "1");
    b.plain(None, kinds::BULLETED, "a");
    b.plain(None, kinds::TODO, "t");
    b.plain(None, kinds::NUMBERED, "2");
    b.plain(None, kinds::DIVIDER, "");
    b.plain(None, kinds::NUMBERED, "3");
    b.plain(None, kinds::PARAGRAPH, "p");
    b.plain(None, kinds::BULLETED, "z");
    let html = b.html();
    assert_eq!(
        html,
        "<ol>\n<li>1</li>\n</ol>\n<ul>\n<li>a</li>\n<li><input type=\"checkbox\" disabled> t</li>\n</ul>\n\
         <ol>\n<li>2</li>\n</ol>\n<hr>\n<ol>\n<li>3</li>\n</ol>\n<p>p</p>\n<ul>\n<li>z</li>\n</ul>\n"
    );
    assert_balanced(&html);
}

#[test]
fn nested_lists_sit_inside_their_item() {
    let mut b = Build::new();
    let top = b.plain(None, kinds::BULLETED, "top");
    let first = b.plain(Some(top), kinds::NUMBERED, "one");
    b.plain(Some(first), kinds::TODO, "deep");
    b.plain(Some(top), kinds::NUMBERED, "two");
    b.plain(Some(top), kinds::BULLETED, "dot");
    b.plain(None, kinds::BULLETED, "next");
    let html = b.html();
    assert_eq!(
        html,
        "<ul>\n<li>top\n<ol>\n<li>one\n<ul>\n<li><input type=\"checkbox\" disabled> deep</li>\n</ul>\n</li>\n\
         <li>two</li>\n</ol>\n<ul>\n<li>dot</li>\n</ul>\n</li>\n<li>next</li>\n</ul>\n"
    );
    assert_balanced(&html);
}

#[test]
fn a_list_as_deep_as_the_limit_is_balanced() {
    let mut b = Build::new();
    let mut parent = None;
    let mut depth = 0;
    while depth < Limits::default().depth {
        let kind = if depth % 2 == 0 { kinds::BULLETED } else { kinds::NUMBERED };
        parent = Some(b.plain(parent, kind, "x"));
        depth += 1;
    }
    let html = b.html();
    assert_eq!(html.matches("<li>").count(), depth);
    assert_eq!(html.matches("</ul>").count() + html.matches("</ol>").count(), depth);
    assert_balanced(&html);
}

#[test]
fn blocks_without_a_form_of_their_own_are_paragraphs() {
    let mut b = Build::new();
    b.draft(None, kinds::CALLOUT, |d| d.text(InlineText::plain("note")).prop("icon", "<i>"));
    b.draft(None, kinds::TOGGLE, |d| d.text(InlineText::plain("fold")).prop("level", 2_i64));
    b.plain(None, kinds::TABLE_OF_CONTENTS, "dropped");
    b.draft(None, "acme.poll", |d| d.text(InlineText::plain("Why?")).prop("x", "<script>"));
    b.plain(None, "", "nameless");
    let html = b.html();
    // An app's type: a `div` naming it around its text (B25).
    assert_eq!(
        html,
        "<p>note</p>\n<p>fold</p>\n<p></p>\n<div data-block-type=\"acme.poll\">Why?</div>\n<p>nameless</p>\n"
    );
}

#[test]
fn a_divider_and_code_keep_their_form_and_spacing() {
    let mut b = Build::new();
    b.plain(None, kinds::DIVIDER, "ignored");
    b.draft(None, kinds::CODE, |d| {
        d.text(InlineText::plain("  a\n\tb  \n\n")).prop("language", "\"><script>")
    });
    b.plain(None, kinds::CODE, "");
    assert_eq!(
        b.html(),
        "<hr>\n<pre><code>  a\n\tb  \n\n</code></pre>\n<pre><code></code></pre>\n"
    );
}

#[test]
fn without_a_registry_every_type_is_rich_text() {
    let mut b = Build::with(Document::new(Arc::new(Registry::new())));
    let marks = Marks::default().with(Mark::Bold);
    b.block(None, kinds::CODE, InlineText::styled("x < y", marks));
    let divider = b.plain(None, kinds::DIVIDER, "text");
    b.plain(Some(divider), kinds::PARAGRAPH, "under");
    let html = b.html();
    assert!(html.starts_with("<pre><strong>x &lt; y</strong></pre>\n<hr>\n"), "{html}");
    assert_balanced(&html);
}

#[test]
fn export_is_repeatable_and_leaves_the_document_alone() {
    let mut b = Build::new();
    let top = b.plain(None, kinds::BULLETED, "a & b");
    b.plain(Some(top), kinds::TODO, "c");
    b.plain(None, kinds::CODE, "<x>");
    let before = to_json_string(&b.doc);
    let revision = b.doc.revision();
    let first = b.html();
    assert_eq!(b.html(), first);
    assert_eq!(to_json_string(&b.doc), before);
    assert_eq!(b.doc.revision(), revision);
    let back = from_json(&before, Arc::new(standard_registry()), Limits::default()).unwrap();
    assert_eq!(to_html(&back), first, "a canonical round trip exports the same HTML");
}

#[test]
fn large_documents_export_whole() {
    let mut b = Build::new();
    for index in 0..5_000 {
        let kind = [kinds::PARAGRAPH, kinds::BULLETED, kinds::NUMBERED][index % 3];
        b.plain(None, kind, "<&>");
    }
    let html = b.html();
    assert_eq!(html.matches("&lt;&amp;&gt;").count(), 5_000);
    assert_eq!(html.matches("<ul>").count(), 1_667);
    assert_balanced(&html);

    let long = "é<".repeat(Limits::default().text_bytes / 3);
    let html = one(kinds::PARAGRAPH, InlineText::plain(&long));
    assert_eq!(html.len(), long.len() / 3 * 6 + "<p></p>\n".len());
}

#[test]
fn every_standard_block_alone_and_nested_is_balanced() {
    let all = [
        kinds::PARAGRAPH,
        kinds::HEADING,
        kinds::BULLETED,
        kinds::NUMBERED,
        kinds::TODO,
        kinds::QUOTE,
        kinds::DIVIDER,
        kinds::CODE,
        kinds::CALLOUT,
        kinds::TOGGLE,
        kinds::TABLE_OF_CONTENTS,
    ];
    let registry = standard_registry();
    for outer in all {
        for inner in all {
            let mut b = Build::new();
            let top = b.plain(None, outer, "outer");
            if registry.allows_child(&BlockKind::new(outer), &BlockKind::new(inner)) {
                b.plain(Some(top), inner, "inner");
            }
            b.plain(None, inner, "after");
            assert_balanced(&b.html());
        }
    }
}

#[test]
fn a_heading_level_below_one_is_the_top_level() {
    for level in [0_i64, -1, i64::MIN] {
        let mut b = Build::new();
        b.draft(None, kinds::HEADING, |d| d.text(InlineText::plain("T")));
        b.doc
            .apply(&Op::SetProp { id: BlockId(1), key: "level".into(), value: Some(level.into()) })
            .expect("a level is accepted");
        assert_eq!(b.html(), "<h1>T</h1>\n", "level {level}");
    }
}

#[test]
fn an_atom_is_written_with_its_label() {
    let attrs = Props::from([("label".into(), "Ada".into())]);
    let mut text = InlineText::plain("hi ");
    text.append(&InlineText::atom(Atom { kind: "mention".into(), attrs }, Marks::default()));
    assert_eq!(one(kinds::PARAGRAPH, text), "<p>hi @Ada</p>\n");
}

#[test]
fn children_are_not_written_inside_a_paragraph_element() {
    for kind in [kinds::PARAGRAPH, kinds::CALLOUT, kinds::TOGGLE, "acme.poll"] {
        let mut b = Build::new();
        let outer = b.plain(None, kind, "outer");
        b.plain(Some(outer), kinds::PARAGRAPH, "inner");
        b.plain(Some(outer), kinds::BULLETED, "item");
        let html = b.html();
        // Everything between a <p> and the next </p> is inline.
        for paragraph in html.split("<p>").skip(1) {
            let inside = paragraph.split("</p>").next().unwrap_or_default();
            assert!(!inside.contains("<ul>"), "{kind}: a list inside <p>:\n{html}");
        }
        assert!(!html.contains("<p>outer\n<p>"), "{kind}: <p> inside <p>:\n{html}");
    }
}

#[test]
fn a_block_with_children_is_written_in_a_div() {
    let mut b = Build::new();
    let outer = b.plain(None, kinds::PARAGRAPH, "outer");
    b.plain(Some(outer), kinds::PARAGRAPH, "inner");
    b.plain(Some(outer), kinds::BULLETED, "item");
    let html = b.html();
    assert_eq!(html, "<div><p>outer</p>\n<p>inner</p>\n<ul>\n<li>item</li>\n</ul>\n</div>\n");
    assert_balanced(&html);
}

#[test]
fn an_atom_label_is_escaped() {
    let attrs = Props::from([("label".into(), "<b>&".into())]);
    let text = InlineText::atom(Atom { kind: "mention".into(), attrs }, Marks::default());
    assert_eq!(one(kinds::PARAGRAPH, text), "<p>@&lt;b&gt;&amp;</p>\n");
}

#[test]
fn a_safe_scheme_in_any_case_is_a_link_with_its_address_as_written() {
    for url in ["HTTPS://EXAMPLE.COM", "Http://example.com/A", "MAILTO:a@example.com"] {
        assert_eq!(linked(url), format!("<p><a href=\"{url}\">label</a></p>\n"));
    }
    // Text that is not a scheme, cut inside a character, is not one.
    for url in ["\u{e9}ttps://example.com", "htt\u{e9}://x", "h\u{1f600}"] {
        assert_eq!(linked(url), "<p>label</p>\n");
    }
}

#[test]
fn a_line_break_in_block_text_is_a_br_and_code_keeps_its_newline() {
    let html = one(kinds::QUOTE, InlineText::plain("one\ntwo\n"));
    assert_eq!(html, "<blockquote>one<br>two<br></blockquote>\n");
    assert_balanced(&html);
    let html = one(kinds::CODE, InlineText::plain("a\n<b>"));
    assert_eq!(html, "<pre><code>a\n&lt;b&gt;</code></pre>\n");
}
