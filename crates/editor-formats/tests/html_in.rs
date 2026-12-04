// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The HTML reader: the allow-list, what is dropped, tolerance of
//! malformed input, entities, limits, and reading back `to_html`.

use std::path::PathBuf;
use std::sync::Arc;

use editor_formats::{from_html, from_markdown, to_html, to_markdown};
use editor_model::{
    BlockDraft, BlockId, BlockSchema, ChildPolicy, ContentKind, DEFAULT_HIGHLIGHT, Document,
    Limits, Mark, Op, PropValue, Registry, SeqIds, kinds,
};

fn registry() -> Arc<Registry> {
    let mut registry = Registry::new();
    for kind in [kinds::PARAGRAPH, kinds::HEADING, kinds::QUOTE] {
        registry.register(BlockSchema::new(kind, ContentKind::Inline, ChildPolicy::None));
    }
    for kind in [kinds::BULLETED, kinds::NUMBERED, kinds::TODO] {
        registry.register(BlockSchema::new(kind, ContentKind::Inline, ChildPolicy::Any));
    }
    registry.register(BlockSchema::new(kinds::DIVIDER, ContentKind::None, ChildPolicy::None));
    registry.register(BlockSchema::new(kinds::CODE, ContentKind::Plain, ChildPolicy::None));
    Arc::new(registry)
}

fn read(html: &str) -> Document {
    from_html(html, registry(), &mut SeqIds::new(1))
}

fn md(html: &str) -> String {
    to_markdown(&read(html))
}

fn texts(doc: &Document) -> Vec<String> {
    doc.flat().iter().map(|id| doc.get(*id).unwrap().content.text().to_owned()).collect()
}

/// What `to_html` keeps of a document: blocks HTML has no element for
/// become paragraphs with their children after them, and empty ones go.
fn html_view(doc: &Document, from: &[BlockId], out: &mut Document, parent: Option<BlockId>) {
    let html_kinds = [
        kinds::PARAGRAPH,
        kinds::HEADING,
        kinds::QUOTE,
        kinds::BULLETED,
        kinds::NUMBERED,
        kinds::TODO,
        kinds::DIVIDER,
        kinds::CODE,
    ];
    for block in from.iter().filter_map(|id| doc.get(*id)) {
        let known = html_kinds.iter().any(|kind| block.kind.is(kind));
        let mut draft =
            BlockDraft::new(block.id, if known { block.kind.as_str() } else { "paragraph" });
        if known {
            draft.props = block.props.clone();
        }
        draft.text = block.content.to_inline();
        let index = out.children(parent).len();
        if known || !draft.text.is_empty() {
            out.apply(&Op::InsertBlock { parent, index, block: draft }).unwrap();
        }
        if known {
            html_view(doc, &block.children, out, Some(block.id));
        } else {
            html_view(doc, &block.children, out, parent);
        }
    }
}

#[test]
fn the_tour_reads_back_from_its_html() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../corpus/tour.md");
    let source = std::fs::read_to_string(path).unwrap();
    let doc = from_markdown(&source, registry(), &mut SeqIds::new(1));
    let mut expected = Document::new(registry());
    html_view(&doc, doc.root(), &mut expected, None);
    let back = from_html(&to_html(&doc), registry(), &mut SeqIds::new(1));
    assert_eq!(to_markdown(&back), to_markdown(&expected));
    assert_eq!(to_html(&back), to_html(&expected));
}

#[test]
fn block_elements_map_to_blocks() {
    let html = "<h1>One</h1><h2>Two</h2><h5>Five</h5><p>a<br>b</p><blockquote><p>q1</p><p>q2</p></blockquote><hr><pre class=\"language-rust\"><code>\nlet x = 1;\n  y\n</code></pre>";
    assert_eq!(
        md(html),
        "# One\n\n## Two\n\n### Five\n\na\nb\n\n> q1\n> q2\n\n---\n\n```rust\nlet x = 1;\n  y\n```\n"
    );
    let doc = read("<pre><code class=\"lang-py extra\">x</code></pre>");
    let code = doc.get(doc.root()[0]).unwrap();
    assert_eq!(code.props.get("language"), Some(&PropValue::Text("py".into())));
}

#[test]
fn lists_nest_and_checkboxes_make_todos() {
    let html = "<ul><li>a<ul><li><p>b</p><ol><li>c<li>d</ol></li></ul></li>\
        <li><input type=checkbox checked> done</li><li><input type=\"checkbox\">open</ul>";
    assert_eq!(md(html), "- a\n  - b\n    1. c\n    2. d\n\n- [x] done\n- [ ] open\n");
    assert_eq!(md("<li>bare</li>"), "- bare\n");
}

#[test]
fn inline_elements_map_to_marks() {
    let doc = read(
        "<p><b>b</b><strong>s</strong> <i>i</i><u>u</u><del>d</del><code>c</code><mark>m</mark> <a href=\"https://x.org/a?b=1&amp;c\">l</a></p>",
    );
    let text = doc.get(doc.root()[0]).unwrap().content.to_inline();
    assert_eq!(text.text(), "bs iudcm l");
    let has = |at: usize, mark: Mark| {
        text.spans()
            .any(|(span, run)| span.contains(&at) && run.marks.iter().any(|got| got == mark))
    };
    assert!(has(0, Mark::Bold) && has(1, Mark::Bold));
    assert!(has(3, Mark::Italic) && has(4, Mark::Underline) && has(5, Mark::Strike));
    assert!(has(6, Mark::Code));
    assert!(has(7, Mark::Highlight(DEFAULT_HIGHLIGHT.into())));
    assert!(has(9, Mark::Link("https://x.org/a?b=1&c".into())));
}

#[test]
fn unsafe_links_keep_their_text_only() {
    for href in
        ["javascript:alert(1)", " JavaScript:x", "data:text/html,x", "vbscript:x", "/relative"]
    {
        let doc = read(&format!("<p><a href=\"{href}\">text</a></p>"));
        let text = doc.get(doc.root()[0]).unwrap().content.to_inline();
        assert_eq!(text.text(), "text");
        assert!(text.runs().iter().all(|run| run.marks.link.is_none()), "{href}");
    }
}

#[test]
fn scripts_styles_frames_and_comments_are_dropped_with_their_content() {
    let html = "<html><head><title>T</title><style>p{}</style></head><body>\
        <script>document.write('<p>x</p>')</script><p>keep<!-- <b>gone</b> --> this</p>\
        <iframe><p>no</p></iframe><object><p>no</p></object><template><template>t</template>t</template>\
        <SCRIPT type=x>alert(1)</SCRIPT ><div><span>un</span>wrapped</div></body></html>";
    let doc = read(html);
    assert_eq!(texts(&doc), ["keep this", "unwrapped"]);
}

#[test]
fn whitespace_collapses_outside_pre() {
    assert_eq!(texts(&read("<p>\n  a \t\n b  <b> c </b>\n</p>")), ["a b c"]);
    assert_eq!(texts(&read("<pre>  a\n\n   b  </pre>")), ["  a\n\n   b  "]);
    assert_eq!(texts(&read("loose  text <p>then</p>")), ["loose text", "then"]);
}

#[test]
fn entities_are_decoded() {
    let doc = read(
        "<p>&amp; &lt;&gt; &quot;&#39; a&nbsp;b &#x1F600; &#65 &copy; &bogus; &#xZZ; &#0; &#xFFFFFFFFFF; & &amp</p>",
    );
    assert_eq!(
        texts(&doc),
        ["& <> \"' a\u{a0}b \u{1F600} A \u{a9} &bogus; &#xZZ; \u{fffd} \u{fffd} & &amp"]
    );
}

#[test]
fn malformed_input_still_reads() {
    let cases = [
        "<p>unclosed <b>bold <i>both",
        "a < b and c <> d </ e",
        "<p attr=\"never closed",
        "<p>cut<",
        "</p></li></ul>stray ends",
        "<ul><li>a</p></ul></ol>",
        "<pre><code>open",
        "<!-- never closed",
        "<<<>>><!doctype html><?xml ?>&#;&#x;&",
        "<a href=javascript:alert(1)>x</a",
        "<li><input type=checkbox checked>",
        "\u{fffc}<p>\u{0}x\u{fffc}</p>",
        "",
    ];
    for html in cases {
        let doc = read(html);
        let _ = (to_markdown(&doc), to_html(&doc));
    }
    assert_eq!(texts(&read("<p>unclosed <b>bold <i>both")), ["unclosed bold both"]);
    assert_eq!(texts(&read("a < b and c <> d")), ["a < b and c <> d"]);
}

#[test]
fn deep_nesting_gives_a_valid_document() {
    for open in ["<div>", "<b>", "<ul><li>", "<blockquote>", "<li>", "<p>", "<pre>", "<template>"] {
        let html = format!("{}deep{}", open.repeat(10_000), "</x>".repeat(100));
        let doc = read(&html);
        assert!(doc.flat().iter().all(|id| doc.depth(*id) <= Limits::default().depth));
        let _ = to_markdown(&doc);
    }
    let doc = read(&format!("{}deep", "<ul><li>x".repeat(10_000)));
    assert_eq!(doc.flat().len(), Limits::default().depth);
}

#[test]
fn limits_are_enforced() {
    let limits = Limits::default();
    let doc = read(&"<p>x</p>".repeat(limits.blocks + 5));
    assert_eq!(doc.len(), limits.blocks);
    let long = "y".repeat(limits.text_bytes + 1);
    assert_eq!(texts(&read(&format!("<p>a</p><p>{long}</p><p>b</p>"))), ["a", "b"]);
    let runs = "<b>x</b>y".repeat(limits.runs);
    assert_eq!(texts(&read(&format!("<p>{runs}</p><p>after</p>"))), ["after"]);
    let past = format!("<p>head</p><!--{}--><p>tail</p>", "-".repeat(limits.paste_bytes));
    assert_eq!(texts(&read(&past)), ["head"], "input past the import limit is cut");
}

#[test]
fn media_blocks_export_as_images_and_links_and_contents_not_at_all() {
    let mut doc = Document::new(registry());
    let blocks = [
        BlockDraft::new(BlockId(1), kinds::IMAGE)
            .prop("src", "https://x.org/a.png")
            .prop("alt", "A"),
        BlockDraft::new(BlockId(2), kinds::IMAGE).prop("src", "kept:b").prop("alt", "B"),
        BlockDraft::new(BlockId(3), kinds::FILE)
            .prop("src", "https://x.org/f.pdf")
            .prop("name", "f.pdf"),
        BlockDraft::new(BlockId(4), kinds::BOOKMARK).prop("url", "javascript:alert(1)"),
        BlockDraft::new(BlockId(5), kinds::TABLE_OF_CONTENTS),
    ];
    for (index, block) in blocks.into_iter().enumerate() {
        doc.apply(&Op::InsertBlock { parent: None, index, block }).unwrap();
    }
    assert_eq!(
        to_html(&doc),
        "<img src=\"https://x.org/a.png\" alt=\"A\">\n<p>B</p>\n\
         <p><a href=\"https://x.org/f.pdf\">f.pdf</a></p>\n<p>javascript:alert(1)</p>\n"
    );
}
