// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The limit on how deep a property, tune or atom attribute nests.

use std::collections::BTreeMap;
use std::sync::Arc;

use editor_model::*;

const NESTING: &str = "value nesting";

fn registry() -> Arc<Registry> {
    let mut registry = Registry::new();
    registry
        .register(BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any))
        .unwrap();
    Arc::new(registry)
}

/// Lists nested `levels` deep, around a number.
fn deep(levels: usize) -> PropValue {
    (0..levels).fold(PropValue::Int(1), |value, _| PropValue::List(vec![value]))
}

fn atom(attr: PropValue) -> InlineText {
    let attrs = Props::from([("deep".to_owned(), attr), ("name".to_owned(), "ada".into())]);
    InlineText::atom(Atom { kind: "mention".into(), attrs }, Marks::default())
}

/// "ab", a mention whose `deep` attribute is `attr`, then "cd".
fn text(attr: PropValue) -> InlineText {
    let mut text = InlineText::plain("abcd");
    text.replace(2..2, &atom(attr)).unwrap();
    text
}

fn block(levels: usize) -> BlockDraft {
    BlockDraft::new(BlockId(1), kinds::PARAGRAPH)
        .text(text(deep(levels)))
        .prop("deep", deep(levels))
        .prop("flat", 7)
}

fn insert(block: BlockDraft) -> Op {
    Op::InsertBlock { parent: None, index: 0, block }
}

fn attrs(doc: &Document) -> Props {
    let block = doc.get(BlockId(1)).unwrap();
    let Content::Inline(inline) = &block.content else { panic!("no inline text") };
    inline.runs().iter().find_map(|run| run.atom.clone()).unwrap().attrs
}

#[test]
fn depth_counts_lists_and_maps() {
    assert_eq!(PropValue::Int(3).depth(), 0);
    assert_eq!(PropValue::List(Vec::new()).depth(), 1);
    assert_eq!(deep(64).depth(), 64);
    let map = PropValue::Map(BTreeMap::from([
        ("a".to_owned(), deep(2)),
        ("b".to_owned(), PropValue::List(vec![deep(5), PropValue::Null])),
    ]));
    assert_eq!(map.depth(), 7);
    // Deep values are measured without running out of stack.
    let mut value = PropValue::Null;
    for _ in 0..100_000 {
        value = PropValue::List(vec![value]);
    }
    assert_eq!(value.depth(), 100_000);
    std::mem::forget(value);
}

#[test]
fn an_edit_holding_a_value_nested_past_the_limit_is_refused() {
    assert_eq!(Limits::default().value_depth, 64);
    let mut doc = Document::new(registry());
    assert_eq!(doc.apply(&insert(block(65))), Err(ModelError::Limit(NESTING)));
    let mut tune = BlockDraft::new(BlockId(1), kinds::PARAGRAPH);
    tune.tunes.insert("deep".into(), deep(65));
    assert_eq!(doc.apply(&insert(tune)), Err(ModelError::Limit(NESTING)));
    let only_atom = BlockDraft::new(BlockId(1), kinds::PARAGRAPH).text(text(deep(65)));
    assert_eq!(doc.apply(&insert(only_atom)), Err(ModelError::Limit(NESTING)));
    assert!(doc.is_empty());

    doc.apply(&insert(block(64))).unwrap();
    assert_eq!(doc.over_limit(BlockId(1)), None);
    let before = doc.revision();
    let id = BlockId(1);
    let set = Op::SetProp { id, key: "flat".into(), value: Some(deep(65)) };
    assert_eq!(doc.apply(&set), Err(ModelError::Limit(NESTING)));
    let set = Op::SetTune { id, key: "t".into(), value: Some(deep(65)) };
    assert_eq!(doc.apply(&set), Err(ModelError::Limit(NESTING)));
    let typed = Op::ReplaceText { id, range: 0..0, with: atom(deep(65)) };
    assert_eq!(doc.apply(&typed), Err(ModelError::Limit(NESTING)));
    assert_eq!(doc.revision(), before);
    assert_eq!(doc.get(id).unwrap().props["flat"], PropValue::Int(7));

    // At the limit, and with a lower limit, the same holds.
    doc.apply(&Op::SetProp { id, key: "flat".into(), value: Some(deep(64)) }).unwrap();
    let mut low = Document::with_limits(registry(), Limits { value_depth: 0, ..Limits::default() });
    low.apply(&insert(BlockDraft::new(BlockId(1), kinds::PARAGRAPH).prop("n", 1))).unwrap();
    let list = Op::SetProp { id, key: "n".into(), value: Some(PropValue::List(Vec::new())) };
    assert_eq!(low.apply(&list), Err(ModelError::Limit(NESTING)));
}

#[test]
fn a_block_from_a_store_comes_in_without_the_value_and_keeps_its_text() {
    let mut doc = Document::new(registry());
    doc.adopt(&insert(block(65))).unwrap();
    let id = BlockId(1);
    let held = doc.get(id).unwrap();
    assert_eq!(held.content.text(), text(deep(65)).text());
    assert_eq!(held.props.keys().collect::<Vec<_>>(), ["flat"]);
    assert_eq!(attrs(&doc).keys().collect::<Vec<_>>(), ["name"]);
    assert_eq!(doc.over_limit(id), Some(NESTING));
    // Edits still work, and are held to the limit.
    doc.apply(&Op::ReplaceText { id, range: 0..1, with: InlineText::plain("x") }).unwrap();
    let set = Op::SetProp { id, key: "deep".into(), value: Some(deep(65)) };
    assert_eq!(doc.apply(&set), Err(ModelError::Limit(NESTING)));

    // Two snapshots of the same block are the same.
    let mut other = Document::new(registry());
    other.adopt(&insert(block(65))).unwrap();
    let mut again = Document::new(registry());
    again.adopt(&insert(block(65))).unwrap();
    assert_eq!(other.get(id), again.get(id));

    // A refresh with no value too deep clears the flag, and one with
    // such a value sets it, even when nothing else differs.
    let kind = doc.get(id).unwrap().kind.clone();
    let flat = Props::from([("flat".to_owned(), PropValue::Int(7))]);
    let shallow = text(deep(1));
    let refresh = |doc: &mut Document, props: Props, text: InlineText| {
        doc.refresh(id, kind.clone(), props, Props::new(), text)
    };
    assert_eq!(refresh(&mut doc, flat.clone(), shallow.clone()), Ok(true));
    assert_eq!(doc.over_limit(id), None);
    let mut with_deep = flat.clone();
    with_deep.insert("deep".into(), deep(200));
    assert_eq!(refresh(&mut doc, with_deep.clone(), shallow.clone()), Ok(true));
    assert_eq!(doc.over_limit(id), Some(NESTING));
    assert_eq!(doc.get(id).unwrap().props, flat);
    assert_eq!(refresh(&mut doc, with_deep, shallow.clone()), Ok(false));
    assert_eq!(refresh(&mut doc, flat.clone(), shallow), Ok(true));
    assert_eq!(doc.over_limit(id), None);
    // Text read back with an atom too deep keeps the atom, not the value.
    doc.set_text(id, text(deep(65))).unwrap();
    assert_eq!(attrs(&doc).keys().collect::<Vec<_>>(), ["name"]);
    assert_eq!(doc.over_limit(id), Some(NESTING));
}

#[test]
fn an_import_leaves_the_value_out_and_flags_the_block() {
    let mut doc = Document::new(registry());
    doc.import(&insert(block(65))).unwrap();
    let id = BlockId(1);
    assert_eq!(doc.get(id).unwrap().props.keys().collect::<Vec<_>>(), ["flat"]);
    assert_eq!(doc.over_limit(id), Some(NESTING));
    // What fits comes in as it is, other limits as for an edit.
    let mut doc = Document::new(registry());
    doc.import(&insert(block(64))).unwrap();
    assert_eq!(doc.get(id).unwrap().props["deep"], deep(64));
    assert_eq!(doc.over_limit(id), None);
    let small = Limits { text_bytes: 2, ..Limits::default() };
    let mut doc = Document::with_limits(registry(), small);
    assert_eq!(doc.import(&insert(block(65))), Err(ModelError::Limit("text per block")));
    assert!(doc.is_empty());
}
