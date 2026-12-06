// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Documents written by a faulty or hostile replica: well-formed
//! bytes whose content is not a valid document.

mod common;

use common::*;
use loro::{ExpandType, ExportMode, LoroDoc, LoroMap, LoroText, StyleConfig, TreeParentId};

/// A document written straight to the replicated form, the way a
/// faulty or hostile replica could.
struct Raw {
    doc: LoroDoc,
}

impl Raw {
    fn new(replica: u64) -> Self {
        let doc = LoroDoc::new();
        doc.set_peer_id(replica).unwrap();
        doc.config_default_text_style(Some(StyleConfig { expand: ExpandType::None }));
        doc.get_tree("blocks").enable_fractional_index(0);
        Self { doc }
    }

    fn node(&self, parent: Option<loro::TreeID>) -> (loro::TreeID, LoroMap) {
        let tree = self.doc.get_tree("blocks");
        let parent = parent.map_or(TreeParentId::Root, TreeParentId::Node);
        let node = tree.create(parent).unwrap();
        (node, tree.get_meta(node).unwrap())
    }

    fn block(&self, parent: Option<loro::TreeID>, id: &str, text: &str) -> loro::TreeID {
        let (node, meta) = self.node(parent);
        meta.insert("id", id).unwrap();
        meta.insert("kind", kinds::PARAGRAPH).unwrap();
        let body = meta.insert_container("text", LoroText::new()).unwrap();
        body.insert(0, text).unwrap();
        node
    }

    fn bytes(&self) -> Vec<u8> {
        self.doc.commit();
        self.doc.export(ExportMode::Snapshot).unwrap()
    }
}

#[test]
fn malformed_blocks_are_skipped_with_their_children() {
    let raw = Raw::new(5);
    // No ID at all.
    let (_, meta) = raw.node(None);
    meta.insert_container("text", LoroText::new()).unwrap();
    // IDs that do not parse, each with a child that would be fine.
    for (bad, child) in [("", "c1"), ("xyz", "c2"), ("123456789012345678901234567890123", "c3")] {
        let node = raw.block(None, bad, "bad id");
        raw.block(Some(node), child, "under a bad id");
    }
    // An ID that is not a string.
    let (_, meta) = raw.node(None);
    meta.insert("id", 7).unwrap();
    meta.insert_container("text", LoroText::new()).unwrap();
    // No text object, and a text that is a plain value.
    let (_, meta) = raw.node(None);
    meta.insert("id", "d1").unwrap();
    let (_, meta) = raw.node(None);
    meta.insert("id", "d2").unwrap();
    meta.insert("text", "not an object").unwrap();
    // A text that is another kind of object.
    let (_, meta) = raw.node(None);
    meta.insert("id", "d3").unwrap();
    meta.insert_container("text", LoroMap::new()).unwrap();
    // A good block, then the same ID again with a child.
    let good = raw.block(None, "a", "good");
    raw.block(Some(good), "b", "child");
    let twin = raw.block(None, "a", "twin");
    raw.block(Some(twin), "e", "under the twin");
    // No type, a type that is not a string, and an unknown type.
    let (_, meta) = raw.node(None);
    meta.insert("id", "f1").unwrap();
    meta.insert_container("text", LoroText::new()).unwrap().insert(0, "untyped").unwrap();
    let (_, meta) = raw.node(None);
    meta.insert("id", "f2").unwrap();
    meta.insert("kind", 3.5).unwrap();
    meta.insert("p:nested", 1).unwrap();
    meta.insert_container("p:object", LoroMap::new()).unwrap();
    meta.insert("unknown key", true).unwrap();
    meta.insert_container("text", LoroText::new()).unwrap();
    raw.block(None, "f3", "x");
    let (_, meta) = raw.node(None);
    meta.insert("id", "F4").unwrap();
    meta.insert("kind", "no such type").unwrap();
    meta.insert_container("text", LoroText::new()).unwrap().insert(0, "kept").unwrap();

    let bytes = raw.bytes();
    let id = |hex: &str| hex.parse::<BlockId>().unwrap();
    let store = Store::open(registry(), 1, &bytes).unwrap();
    let doc = store.snapshot();
    assert_eq!(doc.root(), [id("a"), id("f1"), id("f2"), id("f3"), id("f4")]);
    assert_eq!(doc.children(Some(id("a"))), [id("b")]);
    assert_eq!(doc.len(), 6);
    assert_eq!(doc.get(id("a")).unwrap().content.text(), "good");
    assert_eq!(doc.get(id("f1")).unwrap().kind, registry().default_kind());
    assert_eq!(doc.get(id("f2")).unwrap().kind, registry().default_kind());
    assert_eq!(doc.get(id("f4")).unwrap().kind, BlockKind::new("no such type"));
    assert_eq!(doc.get(id("f4")).unwrap().content.text(), "kept");

    // The same bytes merged into a live store read the same.
    let mut live = Store::new(registry(), 2);
    let own = add(&mut live, None, 0, "own");
    let changes = live.import(&bytes).unwrap();
    assert_eq!(changes.added.len(), 6);
    assert!(live.snapshot().contains(own));
    assert_eq!(live.snapshot().len(), 7);
    assert_matches_bytes(&live, &Limits::default());
    // What was skipped stays in the bytes and is skipped again.
    let reopened = Store::open(registry(), 3, &live.export_snapshot().unwrap()).unwrap();
    assert_same(&reopened.snapshot(), &live.snapshot());
}

#[test]
fn text_with_unexpected_attributes_and_characters_loads() {
    let raw = Raw::new(5);
    let (_, meta) = raw.node(None);
    meta.insert("id", "a").unwrap();
    let body = meta.insert_container("text", LoroText::new()).unwrap();
    // An atom's placeholder with no atom, an atom over ordinary text,
    // marks whose values have the wrong type, and an unknown mark.
    body.insert(0, &format!("a{ATOM_CHAR}b\u{0}c\u{200d}👩‍👩‍👧 e\u{301}")).unwrap();
    body.mark(0..3, "atom", "not a map").unwrap();
    body.mark(1..4, "bold", "yes").unwrap();
    body.mark(2..5, "link", 5).unwrap();
    body.mark(0..2, "no such mark", true).unwrap();
    let (_, meta) = raw.node(None);
    meta.insert("id", "b").unwrap();
    meta.insert("kind", kinds::DIVIDER).unwrap();
    meta.insert_container("text", LoroText::new()).unwrap().insert(0, "stray").unwrap();
    let (_, meta) = raw.node(None);
    meta.insert("id", "c").unwrap();
    meta.insert("kind", kinds::CODE).unwrap();
    let body = meta.insert_container("text", LoroText::new()).unwrap();
    body.insert(0, "plain").unwrap();
    body.mark(0..5, "bold", true).unwrap();

    let bytes = raw.bytes();
    let id = |hex: &str| hex.parse::<BlockId>().unwrap();
    let mut store = Store::open(registry(), 1, &bytes).unwrap();
    let doc = store.snapshot();
    assert_eq!(doc.root(), [id("a"), id("b"), id("c")]);
    assert_eq!(doc.get(id("b")).unwrap().content, Content::None);
    assert_eq!(doc.get(id("c")).unwrap().content, Content::Plain("plain".into()));
    // Reading is deterministic, and the blocks can still be edited.
    assert_same(&doc, &Store::open(registry(), 2, &bytes).unwrap().snapshot());
    let len = doc.get(id("a")).unwrap().content.len();
    store
        .apply(
            &tx(vec![
                replace(id("a"), len..len, "!"),
                replace(id("c"), 0..0, "// "),
                Op::SetKind { id: id("b"), kind: BlockKind::new(kinds::PARAGRAPH) },
            ]),
            None,
        )
        .unwrap();
    assert_eq!(text(&store, id("c")), "// plain");
    assert_matches_bytes(&store, &Limits::default());
}

#[test]
fn a_document_with_no_block_tree_opens_empty() {
    let doc = LoroDoc::new();
    doc.get_map("blocks").insert("id", "a").unwrap();
    doc.get_list("other").insert(0, 1).unwrap();
    doc.get_text("text").insert(0, "loose").unwrap();
    doc.commit();
    let bytes = doc.export(ExportMode::Snapshot).unwrap();
    let mut store = Store::open(registry(), 1, &bytes).unwrap();
    assert!(store.snapshot().is_empty());
    let a = add(&mut store, None, 0, "first");
    assert_eq!(store.snapshot().root(), [a]);
    assert_matches_bytes(&store, &Limits::default());
}
