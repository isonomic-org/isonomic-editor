// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Embeds: the block, putting one in, its limits, and how it is written.

mod common;

use std::sync::Arc;

use common::{Session, sync};
use editor_blocks::standard_registry;
use editor_commands as cmd;
use editor_formats::{
    FormSet, MarkdownMode, from_json, from_markdown, to_html, to_json_string, to_markdown,
    to_markdown_with, to_plain_text,
};
use editor_model::embed::*;
use editor_model::*;

fn sample() -> Embed {
    Embed::new("grid", "sheet/42").title("Q1 *plan*").fallback("Name\tTotal\nPears\t<12>").rows(12)
}

fn insert(s: &mut Session, embed: &Embed) -> bool {
    let doc = s.doc();
    let tx = cmd::insert_embed(&doc, &s.selection, embed, s.store.ids());
    s.run(tx)
}

fn embeds(doc: &Document) -> Vec<Embed> {
    doc.flat().into_iter().filter_map(|id| Embed::of(doc.block_ref(id)?)).collect()
}

fn readable(doc: &Document) -> String {
    to_markdown_with(doc, MarkdownMode::Readable, &FormSet::default())
}

#[test]
fn an_embed_takes_an_empty_paragraph_or_goes_after_text_as_one_undo_step() {
    let mut s = Session::new(1);
    let first = s.doc().root()[0];
    assert!(insert(&mut s, &sample()));
    let doc = s.doc();
    assert_eq!(doc.root()[0], first, "the empty paragraph became the embed");
    assert_eq!(embeds(&doc), [sample()]);
    assert_eq!(s.selection, Selection::caret(doc.root()[1], 0), "the caret is after it");
    s.undo();
    assert!(embeds(&s.doc()).is_empty());
    assert_eq!(s.doc().root(), [first]);

    s.type_text("text");
    assert!(insert(&mut s, &Embed::new("board", "b")));
    let doc = s.doc();
    let kinds: Vec<_> = doc.root().iter().map(|id| doc.get(*id).unwrap().kind.as_str()).collect();
    assert_eq!(kinds, ["paragraph", "embed", "paragraph"]);

    // With blocks selected, after the last of them.
    s.selection = Selection::Blocks(vec![doc.root()[0], doc.root()[1]]);
    assert!(insert(&mut s, &Embed::new("view", "v")));
    let engines: Vec<_> = embeds(&s.doc()).into_iter().map(|embed| embed.engine).collect();
    assert_eq!(engines, ["board", "view"]);
}

#[test]
fn an_embed_with_no_fitting_engine_or_reference_is_refused_and_long_text_is_cut() {
    let mut s = Session::new(1);
    for engine in ["", "Grid", "a b", "isonomic.grid"] {
        assert!(!insert(&mut s, &Embed::new(engine, "x")), "{engine:?}");
    }
    assert!(insert(&mut s, &Embed::new("acme.grid", "x")));
    assert!(!insert(&mut s, &Embed::new("grid", "x".repeat(MOST_REFERENCE_BYTES + 1))));
    let long = "é".repeat(MOST_FALLBACK_BYTES);
    let embed = Embed::new("grid", "x").title(&long).fallback(&long).rows(u16::MAX);
    assert!(insert(&mut s, &embed));
    let kept = embeds(&s.doc()).pop().unwrap();
    assert_eq!((kept.title.len(), kept.fallback.len()), (MOST_TITLE_BYTES, MOST_FALLBACK_BYTES));
    assert_eq!(kept.rows, MOST_ROWS);
}

#[test]
fn a_document_that_does_not_know_embeds_takes_none_and_keeps_those_it_has() {
    let mut s = Session::new(1);
    insert(&mut s, &sample());
    let text = to_json_string(&s.doc());
    let specs = editor_blocks::standard().into_iter().filter(|spec| spec.name() != "embed");
    let older = Arc::new(editor_blocks::registry_of(&specs.collect::<Vec<_>>()));
    let doc = from_json(&text, older, Limits::default()).unwrap();
    let kept = &doc.get(doc.root()[0]).unwrap().props;
    assert_eq!(*kept, sample().to_props());
    let at = Selection::caret(doc.root()[1], 0);
    assert!(cmd::insert_embed(&doc, &at, &sample(), &mut SeqIds::new(90)).is_none());
}

#[test]
fn the_lossless_forms_keep_an_embed_whole() {
    let mut s = Session::new(1);
    insert(&mut s, &sample());
    let doc = s.doc();
    let read = |text: &str| from_json(text, Arc::new(standard_registry()), Limits::default());
    assert_eq!(embeds(&read(&to_json_string(&doc)).unwrap()), [sample()]);
    let markdown = to_markdown(&doc);
    let back = from_markdown(&markdown, Arc::new(standard_registry()), &mut SeqIds::new(9));
    assert_eq!(embeds(&back), [sample()]);
}

#[test]
fn elsewhere_an_embed_is_its_title_and_fallback_and_never_its_reference() {
    let mut s = Session::new(1);
    insert(&mut s, &sample());
    let doc = s.doc();
    assert_eq!(to_plain_text(&doc).trim_end(), "Q1 *plan*\nName\tTotal\nPears\t<12>");
    assert_eq!(readable(&doc), "**Q1 \\*plan\\***\n\nName\tTotal\\\nPears\t\\<12>\n");
    let html = to_html(&doc);
    let wanted = "<div data-block-type=\"embed\"><p><strong>Q1 *plan*</strong></p>\
                  <p>Name\tTotal<br>Pears\t&lt;12&gt;</p></div>\n";
    assert!(html.starts_with(wanted), "{html}");
    for text in [to_plain_text(&doc), readable(&doc), html] {
        assert!(!text.contains("sheet/42"), "{text}");
    }
    // One with neither is its engine's name.
    let mut s = Session::new(1);
    insert(&mut s, &Embed::new("grid", "x"));
    assert_eq!(to_plain_text(&s.doc()).trim_end(), "grid");
}

#[test]
fn a_property_that_does_not_fit_reads_as_empty() {
    let text = to_json_string(&{
        let mut s = Session::new(1);
        insert(&mut s, &sample());
        s.doc()
    });
    let long = format!("\"{}\"", "g".repeat(MOST_ENGINE_BYTES + 1));
    let text = text.replace("\"grid\"", &long).replace("12,", "-4,");
    let doc = from_json(&text, Arc::new(standard_registry()), Limits::default()).unwrap();
    let read = embeds(&doc);
    assert_eq!(read[0].engine, "");
    assert_eq!(read[0].reference, "sheet/42");
    let _ = (to_plain_text(&doc), to_html(&doc), readable(&doc));
}

#[test]
fn a_duplicate_shows_the_same_thing_and_two_replicas_agree() {
    let mut a = Session::new(1);
    insert(&mut a, &sample());
    let mut b = Session::join(&a, 2);
    let id = a.doc().root()[0];
    let doc = a.doc();
    let tx = cmd::duplicate_blocks(&doc, &Selection::Blocks(vec![id]), a.store.ids());
    assert!(a.run(tx));
    assert!(b.run(cmd::set_prop(&b.doc(), id, TITLE, "Renamed".into())));
    sync(&mut a, &mut b);
    assert_eq!(to_json_string(&a.doc()), to_json_string(&b.doc()));
    let read = embeds(&a.doc());
    assert_eq!(read.len(), 2);
    assert!(read.iter().all(|embed| embed.reference == "sheet/42"));
    assert_eq!(read.iter().filter(|embed| embed.title == "Renamed").count(), 1);
}
