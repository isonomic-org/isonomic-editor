// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checked writes (B23): an edit made here that sets a declared
//! property of a registered type to a value that does not fit its
//! definition is refused, whole and unchanged. A key the type does not
//! declare is not checked, so properties of a later version survive.
//! Of the editor's own keys, which start with `$`, an edit may only set
//! `$version` to the type's registered version (B28). Blocks inserted
//! here, as a paste does, and everything from elsewhere are not
//! checked: a value that does not fit is kept and reads as the default.

use crate::{Document, ModelError, Op, PropValue, names};

/// The key a block records its type's version in (B28).
pub const VERSION_KEY: &str = "$version";

impl Document {
    pub(crate) fn checked(&self, op: &Op) -> Result<(), ModelError> {
        let Op::SetProp { id, key, value: Some(value) } = op else { return Ok(()) };
        let Some(block) = self.get(*id) else { return Ok(()) };
        let schema = self.registry().get(&block.kind);
        if names::is_reserved_key(key) {
            let registered = schema.map_or(1, |schema| i64::from(schema.version));
            let fits = key == VERSION_KEY && *value == PropValue::Int(registered);
            return if fits { Ok(()) } else { Err(ModelError::Unfit(key.clone())) };
        }
        let def = schema.and_then(|schema| schema.props.iter().find(|def| def.name == *key));
        match def {
            Some(def) if !def.fits(value) => Err(ModelError::Unfit(key.clone())),
            _ => Ok(()),
        }
    }

    /// As [`Document::apply`], without the checks of this module: for
    /// what comes from elsewhere, which keeps a value that does not fit.
    pub(crate) fn apply_from_elsewhere(&mut self, op: &Op) -> Result<(), ModelError> {
        self.check(op)?;
        self.bounds(op)?;
        self.perform(op)
    }
}
