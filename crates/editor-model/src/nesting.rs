// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The limit on how deep a property, tune or atom attribute value may
//! nest ([`crate::Limits::value_depth`]). An edit made here that would
//! hold a deeper value is refused. A block that loaded bytes, another
//! replica or an import brings with such a value comes in without it:
//! only that property, tune or attribute is left out, the block and
//! all its text are kept, and [`Document::over_limit`] flags the block.
//! What comes in depends only on what the source holds and the limits,
//! so every replica makes the same block of the same bytes.

use crate::{BlockDraft, Document, InlineText, ModelError, Op, Props};

pub(crate) const NESTING: &str = "value nesting";

fn props_too_deep(props: &Props, limit: usize) -> bool {
    props.values().any(|value| value.depth() > limit)
}

pub(crate) fn text_too_deep(text: &InlineText, limit: usize) -> bool {
    text.runs()
        .iter()
        .filter_map(|run| run.atom.as_ref())
        .any(|atom| props_too_deep(&atom.attrs, limit))
}

fn draft_too_deep(draft: &BlockDraft, limit: usize) -> bool {
    props_too_deep(&draft.props, limit)
        || props_too_deep(&draft.tunes, limit)
        || text_too_deep(&draft.text, limit)
}

/// Leaves out every entry nested past `limit`. Whether any was.
pub(crate) fn trim_props(props: &mut Props, limit: usize) -> bool {
    let before = props.len();
    props.retain(|_, value| value.depth() <= limit);
    props.len() != before
}

/// Leaves out every atom attribute nested past `limit`; the atoms and
/// the text stay. Whether any was.
pub(crate) fn trim_text(text: &mut InlineText, limit: usize) -> bool {
    if !text_too_deep(text, limit) {
        return false;
    }
    for atom in text.runs_mut().iter_mut().filter_map(|run| run.atom.as_mut()) {
        trim_props(&mut atom.attrs, limit);
    }
    true
}

impl Document {
    /// Refuses an edit that would hold a value nested past the limit.
    pub(crate) fn nesting(&self, op: &Op) -> Result<(), ModelError> {
        let limit = self.limits().value_depth;
        let deep = match op {
            Op::InsertBlock { block, .. } => draft_too_deep(block, limit),
            Op::SetProp { value, .. } | Op::SetTune { value, .. } => {
                value.as_ref().is_some_and(|value| value.depth() > limit)
            }
            Op::ReplaceText { with, .. } => text_too_deep(with, limit),
            _ => false,
        };
        if deep { Err(ModelError::Limit(NESTING)) } else { Ok(()) }
    }

    /// The operation with every value nested past the limit left out of
    /// the block it inserts, when it inserts one that holds such a
    /// value.
    pub(crate) fn fitted(&self, op: &Op) -> Option<Op> {
        let Op::InsertBlock { parent, index, block } = op else { return None };
        let limit = self.limits().value_depth;
        if !draft_too_deep(block, limit) {
            return None;
        }
        let mut block = block.clone();
        trim_props(&mut block.props, limit);
        trim_props(&mut block.tunes, limit);
        trim_text(&mut block.text, limit);
        Some(Op::InsertBlock { parent: *parent, index: *index, block })
    }

    /// Applies an operation read from imported bytes. As
    /// [`Document::apply`], except that a value that does not fit its
    /// definition is kept (B23), and that a block it inserts comes in
    /// without any property, tune or atom attribute nested past the
    /// limit ([`crate::Limits::value_depth`]), flagged by
    /// [`Document::over_limit`], instead of being refused.
    pub fn import(&mut self, op: &Op) -> Result<(), ModelError> {
        match self.fitted(op) {
            Some(fitted) => {
                self.apply_from_elsewhere(&fitted)?;
                if let Op::InsertBlock { block, .. } = op {
                    self.set_dropped(block.id, true);
                }
                Ok(())
            }
            None => self.apply_from_elsewhere(op),
        }
    }
}
