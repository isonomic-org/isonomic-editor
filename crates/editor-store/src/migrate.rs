// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Recording the prop schema version a block's props were written at.
//!
//! Props are migrated when read and never written back on load. They
//! are written at the current version only when an edit touches the
//! block's props or type: then the migrated props, which are what the
//! snapshot shows, replace the stored ones, and the version is stamped.

use std::collections::HashMap;

use editor_model::{BlockId, Document, Op, Registry};
use loro::{LoroResult, LoroValue};

use crate::convert;
use crate::read::{Handles, PROP, VERSION, version_of};

/// Stamps the block `op` wrote, if `op` writes props or a type and the
/// stored props are older than the type's schema. Newer stored props,
/// from a replica that knows a later schema, are left alone.
pub fn stamp(
    handles: &HashMap<BlockId, Handles>,
    snapshot: &Document,
    registry: &Registry,
    op: &Op,
) -> LoroResult<()> {
    if !matches!(op, Op::InsertBlock { .. } | Op::SetProp { .. } | Op::SetKind { .. }) {
        return Ok(());
    }
    let id = op.target();
    let (Some(handles), Some(block)) = (handles.get(&id), snapshot.get(id)) else {
        return Ok(());
    };
    let current = registry.version(&block.kind);
    let meta = &handles.meta;
    if version_of(meta) >= current {
        return Ok(());
    }
    let LoroValue::Map(stored) = meta.get_value() else { return Ok(()) };
    for key in stored.keys() {
        if let Some(name) = key.strip_prefix(PROP)
            && !block.props.contains_key(name)
        {
            meta.delete(key)?;
        }
    }
    for (name, value) in &block.props {
        let key = format!("{PROP}{name}");
        if stored.get(&key).map(convert::from_value).as_ref() != Some(value) {
            meta.insert(&key, convert::to_value(value))?;
        }
    }
    meta.insert(VERSION, i64::from(current))
}
