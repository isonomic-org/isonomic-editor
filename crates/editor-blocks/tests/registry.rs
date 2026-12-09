// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The standard set passes the checks of registration.

#[test]
fn the_standard_set_registers_whole() {
    let registry = editor_blocks::try_registry_of(&editor_blocks::standard()).expect("no fault");
    for spec in editor_blocks::standard() {
        assert!(registry.is_known(&spec.schema().kind));
    }
}

#[test]
fn a_block_converts_to_a_type_whose_property_the_old_type_would_refuse() {
    use std::sync::Arc;

    use editor_model::*;
    let mut registry = Registry::new();
    for (kind, max) in [("acme.a", 1.), ("acme.b", 9.)] {
        let rule = PropRule::Range { min: 0., max };
        let size = PropDef::new("size", PropType::Int, PropValue::Int(0)).rule(rule);
        let schema = BlockSchema::new(kind, ContentKind::Inline, ChildPolicy::None).prop(size);
        registry.register(schema).unwrap();
    }
    let mut doc = Document::new(Arc::new(registry));
    let block = BlockDraft::new(BlockId(1), "acme.a");
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
    let props = Props::from([("size".to_owned(), PropValue::Int(5))]);
    let selection = Selection::Blocks(vec![BlockId(1)]);
    let tx = editor_commands::convert_block(&doc, &selection, "acme.b", &props).expect("a change");
    for op in &tx.ops {
        doc.apply(op).expect("every step fits");
    }
    let block = doc.get(BlockId(1)).unwrap();
    assert!(block.kind.is("acme.b"));
    assert_eq!(block.props.get("size"), Some(&PropValue::Int(5)));
}
