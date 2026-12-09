// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Values nested far deeper than any limit, written straight to the
//! replicated form by another replica, are read with bounded stack:
//! loading or merging them never fails, the block and its text are
//! kept, the value is left out and the block is flagged.

mod common;

use common::*;
use editor_model::*;
use editor_store::Store;
use loro::{
    ExpandType, ExportMode, LoroDoc, LoroMap, LoroText, LoroValue, StyleConfig, StyleConfigMap,
    TreeParentId,
};

/// Far past what a recursive reader could take on a test thread.
const LEVELS: usize = 100_000;

/// A list `levels` levels deep, built without recursion.
fn deep(levels: usize) -> LoroValue {
    let mut value = LoroValue::from(1i64);
    for _ in 0..levels {
        value = LoroValue::from(vec![value]);
    }
    value
}

/// A replica written straight to the replicated form, with one
/// paragraph `a` holding "x".
fn raw() -> (LoroDoc, LoroMap, LoroText) {
    let doc = LoroDoc::new();
    doc.set_peer_id(5).unwrap();
    let mut styles = StyleConfigMap::new();
    styles.insert("atom".into(), StyleConfig { expand: ExpandType::None });
    doc.config_text_style(styles);
    let tree = doc.get_tree("blocks");
    tree.enable_fractional_index(0);
    let meta = tree.get_meta(tree.create(TreeParentId::Root).unwrap()).unwrap();
    meta.insert("id", "a").unwrap();
    meta.insert("kind", kinds::PARAGRAPH).unwrap();
    let text = meta.insert_container("text", LoroText::new()).unwrap();
    text.insert(0, "x").unwrap();
    doc.commit();
    (doc, meta, text)
}

fn the_block(store: &Store) -> (BlockId, Block) {
    let doc = store.snapshot();
    let [id] = doc.root() else { panic!("one block: {:?}", doc.root()) };
    (*id, doc.get(*id).unwrap().clone())
}

#[test]
fn a_deep_property_and_tune_load_with_their_block_kept() {
    let (doc, meta, _) = raw();
    meta.insert("p:deep", deep(LEVELS)).unwrap();
    meta.insert("t:deep", deep(LEVELS)).unwrap();
    meta.insert("p:shallow", deep(3)).unwrap();
    doc.commit();
    let mut store = Store::new(registry(), 9);
    store.import(&doc.export(ExportMode::Snapshot).unwrap()).unwrap();
    let (id, block) = the_block(&store);
    assert_eq!(block.content.text(), "x");
    assert!(!block.props.contains_key("deep") && !block.tunes.contains_key("deep"));
    assert_eq!(block.props.get("shallow").map(PropValue::depth), Some(3));
    assert!(store.snapshot().over_limit(id).is_some(), "flagged");
}

#[test]
fn a_deep_value_merged_from_another_replica_is_left_out() {
    let (doc, meta, text) = raw();
    let mut store = Store::new(registry(), 9);
    store.import(&doc.export(ExportMode::Snapshot).unwrap()).unwrap();
    let before = doc.oplog_vv();
    meta.insert("p:deep", deep(LEVELS)).unwrap();
    // An atom whose attributes nest as deep.
    let mut attrs = std::collections::HashMap::new();
    attrs.insert("deep".to_string(), deep(LEVELS));
    let mut atom = std::collections::HashMap::new();
    atom.insert("kind".to_string(), LoroValue::from("mention"));
    atom.insert("attrs".to_string(), LoroValue::from(attrs));
    text.insert(1, &ATOM_CHAR.to_string()).unwrap();
    text.mark(1..2, "atom", LoroValue::from(atom)).unwrap();
    doc.commit();
    let update = doc.export(ExportMode::updates(&before)).unwrap();
    store.import(&update).unwrap();
    let (id, block) = the_block(&store);
    assert!(!block.props.contains_key("deep"));
    assert!(block.content.text().starts_with('x'));
    assert!(store.snapshot().over_limit(id).is_some(), "flagged");
    // The other replica's bytes read the same on a fresh load.
    let mut fresh = Store::new(registry(), 10);
    fresh.import(&store.export_snapshot().unwrap()).unwrap();
    assert_eq!(the_block(&fresh).1, block);
}

#[test]
fn a_deep_value_is_left_out_also_under_a_raised_nesting_limit() {
    let (doc, meta, _) = raw();
    meta.insert("p:deep", deep(1000)).unwrap();
    meta.insert("t:deep", deep(LEVELS)).unwrap();
    doc.commit();
    let limits = Limits { value_depth: 300, ..Limits::default() };
    let mut store = Store::with_limits(registry(), 9, limits);
    store.import(&doc.export(ExportMode::Snapshot).unwrap()).unwrap();
    let (id, block) = the_block(&store);
    assert!(!block.props.contains_key("deep") && !block.tunes.contains_key("deep"));
    assert!(store.snapshot().over_limit(id).is_some(), "flagged");
}
