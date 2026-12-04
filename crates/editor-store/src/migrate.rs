// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a block's props are kept, and the schema version and type
//! each was written at.
//!
//! A prop of a type at schema version 1 is kept under `p:<name>`. A
//! prop of a type at a later version is kept under a key that names
//! the version and the type it was written at, so every stored prop
//! says how to read it, whatever was merged next to it. Props are
//! migrated when read and never written back on load. An edit that
//! inserts a block or sets one of its props writes all its props, as
//! the snapshot shows them, at the type's current version.

use std::collections::{BTreeMap, HashMap};

use editor_model::{BlockId, BlockKind, Document, Op, PropValue, Props, Registry};
use loro::{LoroMap, LoroResult, LoroValue};

use crate::convert;
use crate::read::{Handles, PROP};

/// Props of a versioned type: `v:<version>:<type length>:<type>:<name>`.
const TYPED: &str = "v:";
/// The last version and type the props were all written at. Without a
/// type, as an earlier build wrote it, the version is that of `p:` props.
const VERSION: &str = "s:version";
const SCHEMA: &str = "s:schema";

fn typed_key(version: u32, kind: &str, name: &str) -> String {
    format!("{TYPED}{version}:{}:{kind}:{name}", kind.len())
}

/// The version, type and name in a typed key.
fn parse_typed(key: &str) -> Option<(u32, &str, &str)> {
    let (version, rest) = key.strip_prefix(TYPED)?.split_once(':')?;
    let (len, rest) = rest.split_once(':')?;
    let len = len.parse::<usize>().ok()?;
    let kind = rest.get(..len)?;
    let name = rest.get(len..)?.strip_prefix(':')?;
    Some((version.parse().ok()?, kind, name))
}

/// Whether `key` holds a prop.
fn is_prop(key: &str) -> bool {
    key.starts_with(PROP) || parse_typed(key).is_some()
}

fn version_from(value: &LoroValue) -> Option<u32> {
    match value {
        LoroValue::I64(version) => u32::try_from(*version).ok(),
        _ => None,
    }
}

/// A block's props as stored, before they are read as its type.
#[derive(Clone, Debug, Default)]
pub struct Stored {
    plain: Props,
    typed: BTreeMap<(String, u32), Props>,
    version: Option<u32>,
    schema: Option<String>,
}

impl Stored {
    /// Takes `key` if it belongs to the props; `false` otherwise.
    pub fn take(&mut self, key: &str, value: &LoroValue) -> bool {
        if let Some(name) = key.strip_prefix(PROP) {
            self.plain.insert(name.to_owned(), convert::from_value(value));
        } else if let Some((version, kind, name)) = parse_typed(key) {
            let layer = self.typed.entry((kind.to_owned(), version)).or_default();
            layer.insert(name.to_owned(), convert::from_value(value));
        } else if key == VERSION {
            self.version = version_from(value);
        } else if key == SCHEMA {
            self.schema = match value {
                LoroValue::String(kind) => Some(kind.to_string()),
                _ => None,
            };
        } else {
            return false;
        }
        true
    }

    /// The highest version the props of `kind` are known to be at.
    fn newest(&self, kind: &BlockKind) -> u32 {
        let typed = self.typed.keys().filter(|(k, _)| kind.is(k)).map(|(_, version)| *version);
        let marked = match &self.schema {
            Some(schema) if kind.is(schema) => self.version,
            None => self.version,
            Some(_) => None,
        };
        typed.chain(marked).max().unwrap_or(1)
    }

    /// The props as `kind` reads them now. Each version's props are
    /// migrated on their own and the later version wins a name both
    /// have. Props written under another type count as version 1 of
    /// this one. Props at version 1 are migrated even when there are
    /// none, unless the block's props were written at a later version.
    pub fn read(self, registry: &Registry, kind: &BlockKind) -> Props {
        let stamped = self.newest(kind) >= 2;
        let plain_version = if self.schema.is_none() { self.version.unwrap_or(1) } else { 1 };
        let mut groups: BTreeMap<u32, Props> = BTreeMap::new();
        for ((k, _), props) in &self.typed {
            if !kind.is(k) {
                groups.entry(1).or_default().extend(props.clone());
            }
        }
        groups.entry(plain_version.max(1)).or_default().extend(self.plain);
        for ((k, version), props) in self.typed {
            if kind.is(&k) {
                groups.entry(version).or_default().extend(props);
            }
        }
        let mut out = Props::new();
        for (version, props) in groups {
            if props.is_empty() && (version != 1 || stamped) {
                continue;
            }
            out.extend(registry.migrate_props(kind, version, props));
        }
        out
    }
}

/// A block map's stored props.
pub fn stored(meta: &LoroMap) -> Stored {
    let mut stored = Stored::default();
    if let LoroValue::Map(map) = meta.get_value() {
        for (key, value) in map.iter() {
            stored.take(key, value);
        }
    }
    stored
}

/// Writes the props of the block `op` inserted or set a prop on, as
/// the snapshot shows them, at its type's current version, or at a
/// later one a replica that knows a later schema already wrote them
/// at. Props kept anywhere else are deleted. A change of type writes
/// nothing: the props stay at the version and type they were written
/// at, and the new type reads them as its version 1.
pub fn stamp(
    handles: &HashMap<BlockId, Handles>,
    snapshot: &Document,
    registry: &Registry,
    op: &Op,
) -> LoroResult<()> {
    if !matches!(op, Op::InsertBlock { .. } | Op::SetProp { .. }) {
        return Ok(());
    }
    let id = op.target();
    let (Some(handles), Some(block)) = (handles.get(&id), snapshot.get(id)) else {
        return Ok(());
    };
    let meta = &handles.meta;
    let LoroValue::Map(map) = meta.get_value() else { return Ok(()) };
    let target = registry.version(&block.kind).max(stored(meta).newest(&block.kind));
    let key = |name: &str| match target {
        1 => format!("{PROP}{name}"),
        _ => typed_key(target, block.kind.as_str(), name),
    };
    let want: HashMap<String, &PropValue> =
        block.props.iter().map(|(name, value)| (key(name), value)).collect();
    for key in map.keys() {
        if is_prop(key) && !want.contains_key(key) {
            meta.delete(key)?;
        }
    }
    for (key, value) in &want {
        if map.get(key).map(convert::from_value).as_ref() != Some(*value) {
            meta.insert(key, convert::to_value(value))?;
        }
    }
    let marker =
        [(VERSION, LoroValue::I64(i64::from(target))), (SCHEMA, block.kind.as_str().into())];
    for (key, value) in marker {
        match target {
            1 if map.contains_key(key) => meta.delete(key)?,
            1 => {}
            _ if map.get(key) != Some(&value) => meta.insert(key, value)?,
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_keys_read_back_whatever_the_names_hold() {
        for (kind, name) in [("callout", "tone"), ("a:b", "c:d"), ("é", ""), ("", "x")] {
            let key = typed_key(7, kind, name);
            assert_eq!(parse_typed(&key), Some((7, kind, name)));
        }
        for key in ["v:", "v:x:1:a:b", "v:1:9:a:b", "v:1:1:ab", "v:1:1:é:b", "p:tone"] {
            assert_eq!(parse_typed(key), None, "{key}");
        }
    }
}
