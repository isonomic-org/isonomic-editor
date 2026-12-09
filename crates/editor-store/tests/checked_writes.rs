// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checked writes through the store (B23): a local transaction setting
//! a declared property to a value that does not fit is refused whole;
//! the same value from another replica, whose app is another version,
//! is kept and reads as the default.

mod common;

use std::sync::Arc;

use common::tx;
use editor_model::*;
use editor_store::Store;

fn registry(max: f64) -> Arc<Registry> {
    let mut registry = Registry::new();
    registry
        .register(BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any))
        .unwrap();
    let poll = BlockSchema::new("acme.poll", ContentKind::Inline, ChildPolicy::None).prop(
        PropDef::new("votes", PropType::Int, PropValue::Int(0))
            .rule(PropRule::Range { min: 0., max }),
    );
    registry.register(poll).unwrap();
    Arc::new(registry)
}

fn set_votes(n: i64) -> Op {
    Op::SetProp { id: BlockId(1), key: "votes".into(), value: Some(PropValue::Int(n)) }
}

#[test]
fn a_local_write_that_does_not_fit_is_refused_and_one_from_elsewhere_kept() {
    // This app allows up to 10 votes; a newer one allows up to 1000.
    let mut here = Store::new(registry(10.), 1);
    let mut newer = Store::new(registry(1000.), 2);
    let insert =
        Op::InsertBlock { parent: None, index: 0, block: BlockDraft::new(BlockId(1), "acme.poll") };
    here.apply(&tx(vec![insert]), None).unwrap();
    newer.import(&here.export_snapshot().unwrap()).unwrap();
    let before = here.version();
    assert!(here.apply(&tx(vec![set_votes(5), set_votes(50)]), None).is_err());
    assert_eq!(here.version(), before, "refused whole: nothing written");
    assert!(!here.snapshot().get(BlockId(1)).unwrap().props.contains_key("votes"));
    // The newer replica writes 500, which this one cannot write itself.
    newer.apply(&tx(vec![set_votes(500)]), None).unwrap();
    here.import(&newer.export_since(&here.version()).unwrap()).unwrap();
    let doc = here.snapshot();
    let read = doc.block_ref(BlockId(1)).unwrap();
    assert_eq!(read.stored().get("votes"), Some(&PropValue::Int(500)), "kept as written");
    assert_eq!(read.prop("votes"), Some(&PropValue::Int(0)), "reads as the default here");
}
