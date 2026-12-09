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
//! A block written by a newer version of its type is not edited here.

use crate::{BlockId, Content, ContentKind, Document, ModelError, Op, PropValue, names};

/// The key a block records its type's version in (B28).
pub const VERSION_KEY: &str = "$version";

impl Document {
    pub(crate) fn checked(&self, op: &Op) -> Result<(), ModelError> {
        self.not_newer(op)?;
        self.no_table_kind(op)?;
        if let Op::SetTune { id, key, value } = op {
            return self.checked_tune(*id, key, value.as_ref());
        }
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

    /// A registered tune may be set only on a block whose type takes it,
    /// and only to a value that fits it; clearing one is always allowed.
    /// A tune nobody registered is not checked.
    fn checked_tune(
        &self,
        id: BlockId,
        key: &str,
        value: Option<&PropValue>,
    ) -> Result<(), ModelError> {
        let (Some(block), Some(tune), Some(value)) =
            (self.get(id), self.registry().tune(key), value)
        else {
            return Ok(());
        };
        if !self.registry().takes_tune(&block.kind, key) || !tune.fits(value) {
            return Err(ModelError::Unfit(key.to_owned()));
        }
        Ok(())
    }

    /// Refuses an edit of what a block written by a newer version of
    /// its type holds (B28): its type, properties, tunes and text. It
    /// still moves, copies and is removed.
    fn not_newer(&self, op: &Op) -> Result<(), ModelError> {
        let id = match op {
            // Its version is checked as the editor's own key, above; a
            // type change here may clear it.
            Op::SetProp { key, .. } if key == VERSION_KEY => return Ok(()),
            Op::SetKind { id, .. }
            | Op::SetProp { id, .. }
            | Op::SetTune { id, .. }
            | Op::ReplaceText { id, .. }
            | Op::AddMark { id, .. }
            | Op::RemoveMark { id, .. } => *id,
            op if op.is_table_edit() => op.target(),
            _ => return Ok(()),
        };
        if self.is_newer(id) {
            return Err(ModelError::Newer(id));
        }
        Ok(())
    }

    /// Refuses turning a table into a block of another type, or
    /// another block into a table (B34). A type change from elsewhere
    /// is taken as it comes.
    fn no_table_kind(&self, op: &Op) -> Result<(), ModelError> {
        let Op::SetKind { id, kind } = op else { return Ok(()) };
        let Some(block) = self.get(*id) else { return Ok(()) };
        let from = matches!(block.content, Content::Table(_));
        let to = self.registry().content(kind) == ContentKind::Table;
        if (from || to) && block.kind != *kind {
            return Err(ModelError::TableKind(*id));
        }
        Ok(())
    }

    /// Whether `id` was written by a newer version of its type than
    /// the registry holds, so that its type, properties, tunes and text
    /// are not edited here. `false` for a block that is not in the
    /// document or whose type is not registered.
    pub fn is_newer(&self, id: BlockId) -> bool {
        let Some(block) = self.get(id) else { return false };
        let Some(schema) = self.registry().get(&block.kind) else { return false };
        crate::stored_version(&block.props) > schema.version
    }

    /// As [`Document::apply`], without the checks of this module: for
    /// what comes from elsewhere, which keeps a value that does not fit.
    pub(crate) fn apply_from_elsewhere(&mut self, op: &Op) -> Result<(), ModelError> {
        self.check(op)?;
        self.bounds(op)?;
        self.perform(op)
    }
}
