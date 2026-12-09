// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Versions of a block type (B28). A block records the version of its
//! type it was last written under in `$version`, absent when it is 1.
//! A block of an older version reads through its type's migration; it
//! is never written back on load, only on the first local edit that
//! sets one of its properties or tunes ([`Document::upgrade_ops`]).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use crate::{BlockId, BlockKind, Document, Op, PropValue, Props, Registry, VERSION_KEY, names};

/// A type's migration: the properties of a block of version `from`, as
/// the registered version reads them. Pure, deterministic and total; it
/// must leave keys of a later version as they are.
pub type MigrateFn = dyn Fn(u32, Props) -> Props + Send + Sync;

/// A type's migration, as the registry holds it.
#[derive(Clone)]
pub struct Migrate(pub Arc<MigrateFn>);

impl std::fmt::Debug for Migrate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Migrate")
    }
}

/// The version a block's properties say it was written under: its
/// `$version` when that is a whole number of at least 1, and 1
/// otherwise.
pub fn stored_version(props: &Props) -> u32 {
    match props.get(VERSION_KEY) {
        Some(PropValue::Int(n)) => u32::try_from(*n).ok().filter(|n| *n >= 1).unwrap_or(1),
        _ => 1,
    }
}

impl Registry {
    /// Gives a registered type its migration. `false`, changing
    /// nothing, for a type that is not registered.
    pub fn set_migrate(&mut self, kind: &BlockKind, migrate: Migrate) -> bool {
        if !self.is_known(kind) {
            return false;
        }
        self.migrations.insert(kind.clone(), migrate);
        true
    }

    pub fn migrate(&self, kind: &BlockKind) -> Option<&Migrate> {
        self.migrations.get(kind)
    }
}

impl Document {
    /// A block's properties as its registered version reads them, when
    /// it was written under an older one and the type has a migration.
    /// `None` when it needs none, or when the migration panics, in which
    /// case the block reads as stored.
    pub fn migrated(&self, id: BlockId) -> Option<Props> {
        let block = self.get(id)?;
        let registered = self.registry().get(&block.kind)?.version;
        let from = stored_version(&block.props);
        if from >= registered {
            return None;
        }
        let migrate = self.registry().migrate(&block.kind)?.0.clone();
        let props = block.props.clone();
        catch_unwind(AssertUnwindSafe(move || migrate(from, props))).ok()
    }

    /// The operations that write a block's upgrade, for the first local
    /// edit that sets one of its properties or tunes: every key whose
    /// migrated value differs from the stored one and fits, then
    /// `$version` at the registered version. Keys the migration drops
    /// are left in place. Empty when the block needs no upgrade.
    pub fn upgrade_ops(&self, id: BlockId) -> Vec<Op> {
        let (Some(block), Some(migrated)) = (self.get(id), self.migrated(id)) else {
            return Vec::new();
        };
        let Some(schema) = self.registry().get(&block.kind) else { return Vec::new() };
        let fits = |key: &str, value: &PropValue| {
            schema.props.iter().find(|def| def.name == key).is_none_or(|def| def.fits(value))
        };
        let mut ops: Vec<Op> = migrated
            .into_iter()
            .filter(|(key, value)| {
                !names::is_reserved_key(key) && block.props.get(key) != Some(value)
            })
            .filter(|(key, value)| fits(key, value))
            .map(|(key, value)| Op::SetProp { id, key, value: Some(value) })
            .collect();
        let version = PropValue::Int(i64::from(schema.version));
        ops.push(Op::SetProp { id, key: VERSION_KEY.to_owned(), value: Some(version) });
        ops
    }
}
