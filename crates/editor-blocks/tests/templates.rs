// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Templates (B51): a fragment put in as copies that share nothing with
//! the blocks it was made from or with each other.

mod common;

use std::collections::HashSet;

use common::Session;
use editor_blocks::standard_registry;
use editor_commands::{self as cmd, block_link, linked_block};
use editor_formats::{from_json, from_markdown, to_json_string};
use editor_model::*;

/// A template saved and read back, as an app keeps one.
fn saved(doc: &Document) -> Document {
    let registry = std::sync::Arc::new(standard_registry());
    from_json(&to_json_string(doc), registry, Limits::default()).unwrap()
}

fn template(markdown: &str) -> Document {
    let registry = std::sync::Arc::new(standard_registry());
    saved(&from_markdown(markdown, registry, &mut SeqIds::new(900)))
}

fn insert(s: &mut Session, template: &Document) -> bool {
    let doc = s.doc();
    let tx = cmd::insert_template(&doc, &s.selection, template, s.store.ids());
    s.run(tx)
}

fn texts(doc: &Document) -> Vec<String> {
    doc.flat().iter().map(|id| doc.get(*id).unwrap().content.text().to_owned()).collect()
}

#[test]
fn two_inserts_share_no_id() {
    let template = template("# Notes\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n- one\n  - nested\n");
    let mut s = Session::new(1);
    assert!(insert(&mut s, &template));
    let once: HashSet<_> = s.doc().flat().into_iter().collect();
    assert_eq!(once.len(), template.len(), "the empty paragraph is gone");
    // After the last block, not beside the nested one the caret is in.
    s.selection = Selection::Blocks(vec![*s.doc().root().last().unwrap()]);
    assert!(insert(&mut s, &template));
    let doc = s.doc();
    let all: HashSet<_> = doc.flat().into_iter().collect();
    assert_eq!(all.len(), 2 * template.len());
    assert!(template.flat().iter().all(|id| !all.contains(id)), "nor with the template");
    let nested = doc.flat().into_iter().filter(|id| doc.parent(*id).is_some()).count();
    assert_eq!(nested, 2, "nesting is kept");
}

#[test]
fn an_insert_is_one_undo_step_and_goes_after_text() {
    let mut s = Session::new(1);
    s.type_text("text");
    // One paragraph too stays a block of its own.
    assert!(insert(&mut s, &template("line\n")));
    assert_eq!(texts(&s.doc()), ["text", "line"]);
    let last = *s.doc().root().last().unwrap();
    assert_eq!(s.selection, Selection::caret(last, "line".len()));
    s.undo();
    assert_eq!(texts(&s.doc()), ["text"]);
}

#[test]
fn links_between_the_blocks_point_at_the_copies() {
    let mut fragment = template("# Top\n\nsee it and that\n");
    let (heading, line) = (fragment.root()[0], fragment.root()[1]);
    let elsewhere = BlockId(77);
    let link = |block, range| Op::AddMark { id: line, range, mark: Mark::Link(block) };
    // An address before the ID was the old document's.
    let old = format!("https://example.org/doc{}", block_link(heading));
    fragment.apply(&link(old, 4..6)).unwrap();
    fragment.apply(&link(block_link(elsewhere), 11..15)).unwrap();

    let mut s = Session::new(1);
    assert!(insert(&mut s, &saved(&fragment)));
    let doc = s.doc();
    let (heading, line) = (doc.root()[0], doc.root()[1]);
    let text = doc.get(line).unwrap().content.to_inline();
    let links: Vec<_> = text.runs().iter().filter_map(|run| run.marks.link.clone()).collect();
    assert_eq!(links, [block_link(heading), block_link(elsewhere)]);
    assert_eq!(linked_block(&links[0]), Some(heading));
}

#[test]
fn a_template_over_the_documents_limits_is_refused_whole() {
    let mut s = Session::new(1);
    s.type_text("text");
    let empty = Document::new(std::sync::Arc::new(standard_registry()));
    assert!(!insert(&mut s, &empty), "nothing to put in");
    let doc = Document::with_limits(
        s.doc().registry().clone(),
        Limits { blocks: 2, ..Limits::default() },
    );
    let mut doc = doc;
    let id = BlockId(1);
    let block = BlockDraft::new(id, kinds::PARAGRAPH);
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
    let many = template("a\n\nb\n\nc\n");
    let at = Selection::caret(id, 0);
    assert!(cmd::insert_template(&doc, &at, &many, s.store.ids()).is_none());
}
