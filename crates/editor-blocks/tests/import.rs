// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Importing other apps' exports: every format under the caller's
//! limits, and what the editor does not have kept or reported.

use std::sync::Arc;

use editor_blocks::standard_registry;
use editor_formats::*;
use editor_model::*;

fn registry() -> Arc<Registry> {
    Arc::new(standard_registry())
}

fn run(text: &str, format: Format) -> Import {
    import(text, format, registry(), &mut SeqIds::new(1), Limits::default()).unwrap()
}

/// The report as `what count kept|left out` lines.
fn report(import: &Import) -> Vec<String> {
    let line = |u: &Unknown| {
        format!("{} {} {}", u.what, u.count, if u.kept { "kept" } else { "left out" })
    };
    import.unknown.iter().map(line).collect()
}

fn texts(doc: &Document) -> Vec<String> {
    let text = |id| doc.get(id).unwrap().content.to_inline().text().to_owned();
    doc.flat().into_iter().map(text).collect()
}

#[test]
fn formats_are_named_by_extension_and_sniffed_by_content() {
    assert_eq!(Format::from_name("Notes.MD"), Some(Format::Markdown));
    assert_eq!(Format::from_name("page.htm"), Some(Format::Html));
    assert_eq!(Format::from_name("a.json"), Some(Format::Json));
    assert_eq!(Format::from_name("a.txt"), Some(Format::PlainText));
    assert_eq!(Format::from_name("archive.zip"), None);
    assert_eq!(Format::from_name("no extension"), None);
    assert_eq!(Format::sniff("\u{feff}<!DOCTYPE html><p>x"), Format::Html);
    assert_eq!(Format::sniff("  <h1>Title</h1>"), Format::Html);
    assert_eq!(Format::sniff("{\"format\":\"isonomic.doc/1\",\"blocks\":[]}"), Format::Json);
    assert_eq!(Format::sniff("# Title\n\n<b>inline html</b>"), Format::Markdown);
    assert_eq!(Format::sniff("{\"other\": 1}"), Format::Markdown);
}

#[test]
fn html_reports_what_it_left_out_and_what_it_kept_as_text() {
    let html = "<p>a<blink>b</blink><blink>c</blink></p><script>x</script>\
                <img src=y><a href=\"ftp://z\">link</a>";
    let read = run(html, Format::Html);
    assert_eq!(texts(&read.doc), ["abc", "link"]);
    assert_eq!(
        report(&read),
        ["<blink> 2 kept", "image 1 left out", "link 1 kept", "script 1 left out"]
    );
}

#[test]
fn markdown_front_matter_is_kept_as_a_code_block() {
    let md = "---\ntitle: Notes\ntags: [a, b]\n---\n# Notes\n\nBody\n";
    let read = run(md, Format::Markdown);
    let first = read.doc.get(read.doc.root()[0]).unwrap();
    assert!(first.kind.is(kinds::CODE));
    assert_eq!(first.props.get("language"), Some(&PropValue::Text("yaml".into())));
    assert_eq!(texts(&read.doc), ["title: Notes\ntags: [a, b]", "Notes", "Body"]);
    assert_eq!(report(&read), ["front matter 1 kept"]);
}

#[test]
fn a_rule_that_opens_no_front_matter_is_a_divider() {
    let read = run("---\nno end\n", Format::Markdown);
    assert!(read.unknown.is_empty());
    assert!(read.doc.get(read.doc.root()[0]).unwrap().kind.is(kinds::DIVIDER));
}

#[test]
fn markdown_reports_what_other_apps_meant_as_more_than_text() {
    let md = "See [[Other page]] and ![a chart](chart.png)[^1].\n\n<div>raw</div>\n\n\
              ```\n<not counted> [[nor this]]\n```\n";
    let read = run(md, Format::Markdown);
    assert_eq!(
        report(&read),
        ["HTML in Markdown 1 kept", "footnote 1 kept", "image 1 kept", "wiki link 1 kept"]
    );
    assert!(texts(&read.doc)[0].contains("Other page"));
}

#[test]
fn json_keeps_and_reports_blocks_of_unknown_types() {
    let json = r#"{"format":"isonomic.doc/1","blocks":[
        {"id":"1","type":"acme.kanban","content":[{"text":"board"}]},
        {"id":"2","type":"paragraph","content":[{"text":"text"}]}]}"#;
    let read = run(json, Format::Json);
    assert_eq!(read.doc.len(), 2);
    assert_eq!(report(&read), ["type acme.kanban 1 kept"]);
}

#[test]
fn malformed_json_is_refused() {
    let read = import("{", Format::Json, registry(), &mut SeqIds::new(1), Limits::default());
    assert!(matches!(read, Err(FormatError::Syntax(_))));
}

#[test]
fn every_format_is_held_to_the_limits() {
    let big = Limits { paste_bytes: 8, ..Limits::default() };
    for format in [Format::Json, Format::Markdown, Format::Html, Format::PlainText] {
        let read = import("123456789", format, registry(), &mut SeqIds::new(1), big.clone());
        assert_eq!(read.err(), Some(FormatError::TooLarge), "{format:?}");
    }
    let small = Limits { text_bytes: 3, blocks: 2, ..Limits::default() };
    for (format, text) in [
        (Format::Markdown, "abcdef\n\nb\n\nc\n"),
        (Format::Html, "<p>abcdef</p><p>b</p><p>c</p>"),
        (Format::PlainText, "abcdef\nb\nc"),
    ] {
        let read = import(text, format, registry(), &mut SeqIds::new(1), small.clone()).unwrap();
        assert_eq!(texts(&read.doc), ["abc", "b"], "{format:?}");
        assert_eq!(read.cut, vec![read.doc.root()[0]], "{format:?}");
    }
    let small = Limits { text_bytes: 3, ..Limits::default() };
    let md = "---\nlong front matter\n---\nx\n";
    let read = import(md, Format::Markdown, registry(), &mut SeqIds::new(1), small).unwrap();
    assert_eq!(texts(&read.doc), ["lon", "x"]);
    assert_eq!(read.cut, vec![read.doc.root()[0]]);
}
