// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checked writes (B23): an edit made here may not set a declared
//! property to a value that does not fit, nor an editor's `$` key to
//! anything but the registered version. Blocks inserted as a paste
//! does, and what comes from elsewhere, are kept as they are.

use std::sync::Arc;

use editor_model::*;

fn poll_registry(version: u32) -> Arc<Registry> {
    let mut registry = Registry::new();
    let mut schema = BlockSchema::new("acme.poll", ContentKind::Inline, ChildPolicy::None).prop(
        PropDef::new("votes", PropType::Int, PropValue::Int(0))
            .rule(PropRule::Range { min: 0., max: 100. }),
    );
    schema.version = version;
    registry.register(schema).unwrap();
    registry
        .register(BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any))
        .unwrap();
    Arc::new(registry)
}

fn doc(version: u32) -> Document {
    let mut doc = Document::new(poll_registry(version));
    let block = BlockDraft::new(BlockId(1), "acme.poll");
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
    doc
}

fn set(key: &str, value: PropValue) -> Op {
    Op::SetProp { id: BlockId(1), key: key.into(), value: Some(value) }
}

#[test]
fn a_declared_property_must_fit() {
    let mut doc = doc(1);
    assert_eq!(doc.apply(&set("votes", PropValue::Int(7))), Ok(()));
    let before = doc.get(BlockId(1)).unwrap().clone();
    assert_eq!(
        doc.apply(&set("votes", PropValue::Int(101))),
        Err(ModelError::Unfit("votes".into()))
    );
    assert_eq!(
        doc.apply(&set("votes", PropValue::Text("7".into()))),
        Err(ModelError::Unfit("votes".into()))
    );
    assert_eq!(doc.get(BlockId(1)).unwrap(), &before, "refused, nothing changed");
    // Clearing goes through, and an undeclared key is not checked.
    let clear = Op::SetProp { id: BlockId(1), key: "votes".into(), value: None };
    assert_eq!(doc.apply(&clear), Ok(()));
    assert_eq!(doc.apply(&set("from_later", PropValue::Bool(true))), Ok(()));
}

#[test]
fn only_the_registered_version_may_be_set() {
    let mut doc = doc(3);
    assert_eq!(doc.apply(&set(VERSION_KEY, PropValue::Int(3))), Ok(()));
    for wrong in [PropValue::Int(2), PropValue::Int(4), PropValue::Text("3".into())] {
        assert!(doc.apply(&set(VERSION_KEY, wrong)).is_err());
    }
    assert!(doc.apply(&set("$other", PropValue::Int(1))).is_err(), "other $ keys are the editor's");
    // A type nobody registered is at version 1.
    let other = BlockDraft::new(BlockId(2), "acme.gone");
    doc.apply(&Op::InsertBlock { parent: None, index: 1, block: other }).unwrap();
    let version =
        |value| Op::SetProp { id: BlockId(2), key: VERSION_KEY.into(), value: Some(value) };
    assert!(doc.apply(&version(PropValue::Int(1))).is_ok());
    assert!(doc.apply(&version(PropValue::Int(2))).is_err());
}

#[test]
fn inserted_and_imported_blocks_keep_what_does_not_fit() {
    let mut doc = doc(1);
    // A paste of a block written by another app version.
    let pasted = BlockDraft::new(BlockId(2), "acme.poll").prop("votes", PropValue::Int(500));
    assert_eq!(doc.apply(&Op::InsertBlock { parent: None, index: 1, block: pasted }), Ok(()));
    let read = doc.block_ref(BlockId(2)).unwrap();
    assert_eq!(read.stored().get("votes"), Some(&PropValue::Int(500)));
    assert_eq!(read.prop("votes"), Some(&PropValue::Int(0)), "it reads as the default");
    // From elsewhere: an update setting it is kept too.
    assert_eq!(
        doc.import(&Op::SetProp {
            id: BlockId(1),
            key: "votes".into(),
            value: Some(PropValue::Int(-3))
        }),
        Ok(())
    );
    assert_eq!(doc.get(BlockId(1)).unwrap().props.get("votes"), Some(&PropValue::Int(-3)));
}

#[test]
fn a_property_is_checked_against_the_type_the_block_has_by_then() {
    // Two types share a property name with different rules: setting the
    // type first, then the value, goes through.
    let mut registry = Registry::new();
    let a = BlockSchema::new("acme.a", ContentKind::Inline, ChildPolicy::None).prop(
        PropDef::new("size", PropType::Int, PropValue::Int(0))
            .rule(PropRule::Range { min: 0., max: 1. }),
    );
    let b = BlockSchema::new("acme.b", ContentKind::Inline, ChildPolicy::None).prop(
        PropDef::new("size", PropType::Int, PropValue::Int(0))
            .rule(PropRule::Range { min: 0., max: 9. }),
    );
    registry.register(a).unwrap();
    registry.register(b).unwrap();
    let mut doc = Document::new(Arc::new(registry));
    doc.apply(&Op::InsertBlock {
        parent: None,
        index: 0,
        block: BlockDraft::new(BlockId(1), "acme.a"),
    })
    .unwrap();
    assert!(doc.apply(&set("size", PropValue::Int(5))).is_err(), "too big for acme.a");
    doc.apply(&Op::SetKind { id: BlockId(1), kind: BlockKind::new("acme.b") }).unwrap();
    assert_eq!(doc.apply(&set("size", PropValue::Int(5))), Ok(()));
}
