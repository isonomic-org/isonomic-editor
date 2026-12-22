// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Synced blocks, headless (B53): blocks moved into a shared document
//! and taken out again, and what a page with one is written as.

mod common;

use std::sync::Arc;

use common::Session;
use editor_blocks::{normalizer, standard_registry};
use editor_commands as cmd;
use editor_formats::*;
use editor_model::synced::MOST_FALLBACK_BYTES;
use editor_model::*;
use editor_store::Store;

fn page(markdown: &str) -> Session {
    let mut s = Session::new(1);
    let doc = read(markdown);
    let at = s.selection.clone();
    let tx = cmd::insert_template(&s.doc(), &at, &doc, s.store.ids());
    assert!(s.run(tx));
    s
}

fn read(markdown: &str) -> Document {
    from_markdown(markdown, Arc::new(standard_registry()), &mut SeqIds::new(900))
}

/// The shared document an app would open with these blocks.
fn shared(content: &Document) -> Store {
    let mut store = Store::new(Arc::new(standard_registry()), 1);
    store.set_normalizer(normalizer());
    let tx = Transaction { ops: content.insert_ops(), selection: None, intent: Intent::Command };
    store.apply_unrecorded(&tx).unwrap();
    store
}

fn share(s: &mut Session, blocks: &[BlockId]) -> Option<Store> {
    let (doc, chosen) = (s.doc(), Selection::Blocks(blocks.to_vec()));
    let content = cmd::blocks_to_share(&doc, &chosen)?;
    let placed = Synced::new("doc-1", synced_fallback(&content));
    let tx = cmd::turn_into_synced(&doc, &chosen, &placed, s.store.ids());
    assert!(s.run(tx));
    Some(shared(&content))
}

fn readable(doc: &Document) -> String {
    to_markdown_with(doc, MarkdownMode::Readable, &FormSet::default())
}

const PAGE: &str = "# Top\n\n- one\n  - nested\n- two\n\nend\n";

#[test]
fn blocks_move_into_a_shared_document_and_back_out_as_copies() {
    let mut s = page(PAGE);
    let root = s.doc().root().to_vec();
    let store = share(&mut s, &root[1..3]).unwrap();
    let doc = s.doc();
    let kinds: Vec<_> = doc.root().iter().map(|id| doc.get(*id).unwrap().kind.as_str()).collect();
    assert_eq!(kinds, ["heading", "synced", "paragraph"]);
    assert_eq!(s.selection, Selection::Blocks(vec![doc.root()[1]]));
    assert_eq!(to_markdown(&store.snapshot()), "- one\n  - nested\n- two\n");

    let placed = doc.root()[1];
    let tx = cmd::unsync(&doc, placed, &store.snapshot(), s.store.ids());
    assert!(s.run(tx));
    assert_eq!(to_markdown(&s.doc()), PAGE);
    assert!(root[1..3].iter().all(|id| !s.doc().contains(*id)), "the copies are new blocks");
    s.undo();
    assert!(s.doc().contains(placed), "one undo step");
    s.undo();
    assert_eq!(s.doc().root(), root, "and one to make it");
}

#[test]
fn a_shared_document_holds_no_other() {
    let mut s = page(PAGE);
    let root = s.doc().root().to_vec();
    share(&mut s, &root[..1]).unwrap();
    let all = s.doc().root().to_vec();
    assert!(cmd::blocks_to_share(&s.doc(), &Selection::Blocks(all)).is_none());
    // Nor does one that got there some other way come out.
    let mut content = read("text\n");
    let block = BlockDraft::new(BlockId(5), kinds::SYNCED).props(Synced::new("x", "").to_props());
    content.apply(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
    let placed = s.doc().root()[0];
    let tx = cmd::unsync(&s.doc(), placed, &content, s.store.ids());
    assert!(s.run(tx));
    assert_eq!(s.doc().get(s.doc().root()[0]).unwrap().content.text(), "text");
}

#[test]
fn placing_it_again_and_taking_an_empty_one_apart() {
    let mut s = page("text\n");
    let doc = s.doc();
    let end = Selection::Blocks(vec![doc.root()[0]]);
    for bad in ["".to_owned(), "x".repeat(257)] {
        let placed = Synced::new(bad, "");
        assert!(cmd::insert_synced(&doc, &end, &placed, s.store.ids()).is_none());
    }
    let tx = cmd::insert_synced(&doc, &end, &Synced::new("doc-1", ""), s.store.ids());
    assert!(s.run(tx));
    let placed = s.doc().root()[1];
    let empty = Document::new(Arc::new(standard_registry()));
    let tx = cmd::unsync(&s.doc(), placed, &empty, s.store.ids());
    assert!(s.run(tx));
    let doc = s.doc();
    let left = doc.get(doc.root()[1]).unwrap();
    assert!(left.kind.is(kinds::PARAGRAPH) && left.content.is_empty());
}

#[test]
fn a_page_is_written_with_what_its_synced_blocks_show() {
    let mut s = page(PAGE);
    let root = s.doc().root().to_vec();
    let store = share(&mut s, &root[1..3]).unwrap();
    let doc = s.doc();
    let whole = read(PAGE);
    // From the copy the page keeps.
    assert_eq!(to_plain_text(&doc), to_plain_text(&whole));
    assert_eq!(to_html(&doc), to_html(&whole));
    assert_eq!(readable(&doc), readable(&whole));
    // From what is loaded.
    let later = |id: &str| (id == "doc-1").then(|| read("later\n"));
    assert_eq!(readable(&expand_synced(&doc, &later)), "# Top\n\nlater\n\nend\n");
    assert!(matches!(expand_synced(&whole, &later), std::borrow::Cow::Borrowed(_)));
    assert_eq!(to_markdown(&store.snapshot()), "- one\n  - nested\n- two\n");

    // The lossless forms keep the block itself.
    let registry = Arc::new(standard_registry());
    let json = from_json(&to_json_string(&doc), registry.clone(), Limits::default()).unwrap();
    let markdown = from_markdown(&to_markdown(&doc), registry, &mut SeqIds::new(90));
    for read in [json, markdown] {
        let synced = Synced::of(read.block_ref(read.root()[1]).unwrap()).unwrap();
        assert_eq!(synced.shared, "doc-1");
        assert!(read_fallback(&read, read.root()[1]).is_some());
    }
}

#[test]
fn the_copy_a_page_keeps_is_whole_blocks_within_its_limit() {
    let line = "word ".repeat(200);
    let content = read(&format!("{line}\n\n").repeat(200));
    let kept = synced_fallback(&content);
    assert!(kept.len() <= MOST_FALLBACK_BYTES && kept.len() > MOST_FALLBACK_BYTES / 2);
    let registry = Arc::new(standard_registry());
    let back = from_json(&kept, registry, Limits::default()).unwrap();
    assert!(!back.is_empty() && back.len() < content.len());
    assert_eq!(synced_fallback(&read(&"x".repeat(MOST_FALLBACK_BYTES))), "");
}
