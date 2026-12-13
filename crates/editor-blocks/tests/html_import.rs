// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! HTML import through the allow-list: what the export writes reads
//! back, nothing unsafe gets in, the limits hold, and no input is slow.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use editor_blocks::standard_registry;
use editor_formats::*;
use editor_model::*;

fn registry() -> Arc<Registry> {
    Arc::new(standard_registry())
}

fn read(html: &str) -> Document {
    from_html(html, registry(), &mut SeqIds::new(1))
}

fn corpus(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../corpus").join(name);
    std::fs::read_to_string(path).unwrap()
}

/// Every run of every block's text and every table cell, in order.
fn runs(doc: &Document) -> Vec<(String, Marks)> {
    let mut out = Vec::new();
    for id in doc.flat() {
        let block = doc.get(id).unwrap();
        let mut texts = vec![block.content.to_inline()];
        if let Some(table) = block.content.table() {
            texts.extend(table.filled_cells().into_iter().map(|(_, text)| text.clone()));
        }
        for text in texts {
            // An atom's placeholder is the one U+FFFC a text may hold.
            for (span, run) in text.spans().filter(|(_, run)| run.atom.is_none()) {
                out.push((text.text()[span].to_owned(), run.marks.clone()));
            }
        }
    }
    out
}

/// The export of a document reads back as a document whose export is
/// the same: the HTML the editor writes loses nothing more on the way
/// back in.
#[test]
fn the_export_reads_back_to_the_same_export() {
    for name in ["tour.json", "tables.json"] {
        let doc = from_json(&corpus(name), registry(), Limits::default()).unwrap();
        let html = to_html(&doc);
        let again = to_html(&read(&html));
        assert_eq!(again, html, "{name}");
    }
}

#[test]
fn reading_is_deterministic() {
    let html = corpus("tour.html");
    assert_eq!(to_json_string(&read(&html)), to_json_string(&read(&html)));
}

#[test]
fn input_past_the_paste_limit_is_refused() {
    let limits = Limits { paste_bytes: 10, ..Limits::default() };
    let read = from_html_with_limits("<p>12345678901</p>", registry(), &mut SeqIds::new(1), limits);
    assert_eq!(read.err(), Some(FormatError::TooLarge));
}

#[test]
fn text_past_the_text_limit_is_cut_and_named() {
    let limits = Limits { text_bytes: 4, ..Limits::default() };
    let html = "<p>abcdefgh</p><p>ok</p>";
    let read = from_html_with_limits(html, registry(), &mut SeqIds::new(1), limits).unwrap();
    let first = read.doc.root()[0];
    assert_eq!(read.doc.get(first).unwrap().content.to_inline().text(), "abcd");
    assert_eq!(read.cut, vec![first]);
}

#[test]
fn lists_nested_past_the_depth_limit_are_flattened_at_it() {
    let html = "<ul><li>a".repeat(100) + &"</li></ul>".repeat(100);
    let doc = read(&html);
    assert_eq!(doc.len(), 100, "no item is lost");
    let deepest = doc.flat().into_iter().map(|id| doc.depth(id)).max().unwrap();
    assert_eq!(deepest, doc.limits().depth);
}

#[test]
fn blocks_past_the_block_limit_are_left_out() {
    let limits = Limits { blocks: 5, ..Limits::default() };
    let html = "<p>a</p>".repeat(20);
    let read = from_html_with_limits(&html, registry(), &mut SeqIds::new(1), limits).unwrap();
    assert_eq!(read.doc.len(), 5);
}

#[test]
fn a_table_past_its_limits_is_kept_as_text() {
    let limits = Limits { table_columns: 2, ..Limits::default() };
    let html = "<table><tr><td>a</td><td>b</td><td>c</td></tr></table>";
    let read = from_html_with_limits(html, registry(), &mut SeqIds::new(1), limits).unwrap();
    let only = read.doc.get(read.doc.root()[0]).unwrap();
    assert!(only.kind.is(kinds::PARAGRAPH));
    assert_eq!(only.content.to_inline().text(), "a\tb\tc");
}

#[test]
fn a_table_without_a_table_type_is_kept_as_text() {
    let specs = editor_blocks::standard().into_iter().filter(|spec| spec.name() != "table");
    let registry = Arc::new(editor_blocks::registry_of(&specs.collect::<Vec<_>>()));
    let mut ids = SeqIds::new(1);
    let doc = from_html("<table><tr><td>a</td><td>b</td></tr></table>", registry, &mut ids);
    assert_eq!(doc.get(doc.root()[0]).unwrap().content.to_inline().text(), "a\tb");
}

/// A small seeded generator, so the test is the same on every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[(self.next() % from.len() as u64) as usize]
    }
}

const PIECES: &[&str] = &[
    "<p>",
    "</p>",
    "<div>",
    "</div>",
    "<ul>",
    "</ul>",
    "<ol>",
    "<li>",
    "</li>",
    "<b>",
    "</b>",
    "<i>",
    "</i>",
    "<a href=\"javascript:alert(1)\">",
    "<a href=\"https://ok.example\">",
    "</a>",
    "<a href=\"jav&#x61;script:x\">",
    "<script>",
    "</script>",
    "<style>",
    "<blockquote>",
    "</blockquote>",
    "<pre>",
    "</pre>",
    "<h1>",
    "</h1>",
    "<table>",
    "<tr>",
    "<td>",
    "<th>",
    "</td>",
    "</table>",
    "<br>",
    "<hr>",
    "<img src=x onerror=y>",
    "<input type=checkbox>",
    "<!--",
    "-->",
    "<",
    ">",
    "&",
    "&amp;",
    "&#0;",
    "&#x1;",
    "text",
    " ",
    "\n",
    "日本",
    "\u{fffc}",
    "<time datetime=\"2026-01-02\">",
    "</time>",
    "<code>",
    "</code>",
    "<x-y>",
    "</",
];

#[test]
fn any_mix_of_markup_reads_to_a_valid_safe_document() {
    let mut rng = Rng(0x5eed_1234);
    for _ in 0..400 {
        let len = (rng.next() % 60) as usize;
        let html: String = (0..len).map(|_| rng.pick(PIECES)).collect();
        let doc = read(&html);
        for (text, marks) in runs(&doc) {
            assert!(!text.contains('\u{fffc}'), "{html:?}");
            assert!(!text.chars().any(|c| c.is_control() && c != '\t' && c != '\n'), "{html:?}");
            if let Some(link) = &marks.link {
                assert!(link.starts_with("https://") || link.starts_with("http://"), "{html:?}");
            }
            assert!(!text.contains("alert"), "{html:?}");
        }
        assert!(doc.flat().into_iter().all(|id| doc.depth(id) <= doc.limits().depth));
    }
}

/// Inputs shaped to make a reader slow: deep nesting, closers that
/// match nothing, endless tags and comments, each read in well under a
/// second per megabyte even unoptimized.
#[test]
fn no_input_is_slow() {
    let n = 50_000;
    let cases = [
        "<b>".repeat(n) + &"</i>".repeat(n),
        "<div>".repeat(n) + "text",
        "<li>".repeat(n),
        "<blockquote>".repeat(n) + "x",
        "<ul><li>".repeat(n),
        "<table><tr><td>".repeat(n),
        "<!--".repeat(n),
        "<a href='".repeat(n),
        "</p>".repeat(n),
        "<p>a</p>".repeat(n),
        "&amp".repeat(n),
        "<script>".repeat(n) + &"</scrip".repeat(n),
        "<b>a</b> <i>b</i> ".repeat(n),
        "<table><tr>".to_owned() + &"<td><b>a</b> b<br>c</td>".repeat(n),
    ];
    for html in cases {
        let start = Instant::now();
        let _ = read(&html);
        let took = start.elapsed();
        assert!(took < Duration::from_secs(8), "{} took {took:?}", &html[..20]);
    }
}
