// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a type clears when a block of it is pasted or duplicated (B25):
//! what must not exist twice, such as a vote count or an outside ID.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use crate::{BlockKind, Props, Registry, names};

/// A type's duplicate hook: changes the properties of a copy. Pure.
pub type DuplicateFn = dyn Fn(&mut Props) + Send + Sync;

/// A type's duplicate hook, as the registry holds it.
#[derive(Clone)]
pub struct Duplicate(pub Arc<DuplicateFn>);

impl std::fmt::Debug for Duplicate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Duplicate")
    }
}

impl Registry {
    /// Gives a registered type its duplicate hook. `false`, changing
    /// nothing, for a type that is not registered.
    pub fn set_duplicate(&mut self, kind: &BlockKind, duplicate: Duplicate) -> bool {
        if !self.is_known(kind) {
            return false;
        }
        self.duplicates.insert(kind.clone(), duplicate);
        true
    }

    /// The properties a copy of a block of `kind` with `props` gets:
    /// through the type's hook when it has one. The hook gets them as
    /// stored, maybe of an earlier version of the type (B28). The
    /// editor's own `$` keys are the original's whatever the hook does,
    /// and a hook that panics leaves them all as they were.
    pub fn duplicated(&self, kind: &BlockKind, props: &Props) -> Props {
        let Some(Duplicate(hook)) = self.duplicates.get(kind) else { return props.clone() };
        let mut copy = props.clone();
        if catch_unwind(AssertUnwindSafe(|| hook(&mut copy))).is_err() {
            return props.clone();
        }
        copy.retain(|key, _| !names::is_reserved_key(key));
        for (key, value) in props.iter().filter(|(key, _)| names::is_reserved_key(key)) {
            copy.insert(key.clone(), value.clone());
        }
        copy
    }
}
