// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The limits on what one block holds: its text, its runs of marks and
//! its properties. They bind edits made here. A block that arrives
//! past one is held as it arrived and may shrink but not grow, up to a
//! ceiling ([`crate::Limits::ceiling`]) past which it is not taken in.

use crate::{BlockId, Content, Document, InlineText, ModelError, Op, PropValue, Props, props_size};

const TEXT: &str = "text per block";
const RUNS: &str = "marks per block";
const PROPS: &str = "props per block";

/// The bytes a block's properties and tunes hold together. They may
/// hold as many as its text.
fn held_bytes(props: &Props, tunes: &Props) -> usize {
    props_size(props).saturating_add(props_size(tunes))
}

fn runs(content: &Content) -> usize {
    match content {
        Content::Inline(inline) => inline.runs().len(),
        _ => 0,
    }
}

impl Document {
    /// The content limit a block is past, if any. Such a block came
    /// from another replica or from loaded bytes; edits here cannot
    /// make it larger. A block that came in without a value nested past
    /// the limit its source held ([`crate::Limits::value_depth`]) is
    /// flagged as well.
    pub fn over_limit(&self, id: BlockId) -> Option<&'static str> {
        let block = self.get(id)?;
        let limits = self.limits();
        if block.content.len() > limits.text_bytes {
            Some(TEXT)
        } else if runs(&block.content) > limits.runs {
            Some(RUNS)
        } else if block.props.len().max(block.tunes.len()) > limits.props
            || held_bytes(&block.props, &block.tunes) > limits.text_bytes
        {
            Some(PROPS)
        } else if let Some(which) = block.content.table().and_then(|table| self.table_over(table)) {
            Some(which)
        } else if self.dropped(id) {
            Some(crate::nesting::NESTING)
        } else {
            None
        }
    }

    /// Refuses an edit that would leave a block past a content limit
    /// and larger than it is. The operation has passed the checks of
    /// its blocks and ranges.
    pub(crate) fn bounds(&self, op: &Op) -> Result<(), ModelError> {
        self.nesting(op)?;
        let limits = self.limits();
        let block = |id: &BlockId| self.get(*id).ok_or(ModelError::UnknownBlock(*id));
        // Refuses a property that would be one too many, or that would
        // take the bytes of the block's properties and tunes past the
        // limit and make them larger.
        let room = |id: &BlockId, tune: bool, key: &String, value: &Option<PropValue>| {
            let block = block(id)?;
            let held = if tune { &block.tunes } else { &block.props };
            if value.is_some() && !held.contains_key(key) && held.len() >= limits.props {
                return Err(ModelError::Limit(PROPS));
            }
            let entry = |value: Option<&PropValue>| {
                value.map_or(0, |value| key.len().saturating_add(value.size()))
            };
            let old = held_bytes(&block.props, &block.tunes);
            let new =
                old.saturating_sub(entry(held.get(key))).saturating_add(entry(value.as_ref()));
            if new > limits.text_bytes && new > old {
                Err(ModelError::Limit(PROPS))
            } else {
                Ok(())
            }
        };
        match op {
            Op::InsertBlock { block, .. } => {
                if let Some(table) = &block.table {
                    self.draft_bounds(table)?;
                }
                if block.text.len() > limits.text_bytes {
                    Err(ModelError::Limit(TEXT))
                } else if block.text.runs().len() > limits.runs {
                    Err(ModelError::Limit(RUNS))
                } else if block.props.len().max(block.tunes.len()) > limits.props
                    || held_bytes(&block.props, &block.tunes) > limits.text_bytes
                {
                    Err(ModelError::Limit(PROPS))
                } else {
                    Ok(())
                }
            }
            Op::SetProp { id, key, value } => room(id, false, key, value),
            Op::SetTune { id, key, value } => room(id, true, key, value),
            Op::ReplaceText { id, range, with } => {
                let content = &block(id)?.content;
                let old = content.len();
                let removed = range.end.saturating_sub(range.start);
                let new = old.saturating_sub(removed).saturating_add(with.len());
                if new > limits.text_bytes && new > old {
                    return Err(ModelError::Limit(TEXT));
                }
                // At most this many runs, counted without copying: the
                // runs the range covers go, and at most two pieces stay.
                // The edit is made on a copy only when that is too many.
                let kept = match content.runs_over(range.clone()) {
                    0 => content.run_count() + 1,
                    gone => (content.run_count() + 2).saturating_sub(gone),
                };
                let most = kept + with.runs().len();
                self.runs_after(content, most, |inline| inline.replace(range.clone(), with))
            }
            Op::AddMark { id, range, mark } => {
                let content = &block(id)?.content;
                let most = runs(content) + 2;
                self.runs_after(content, most, |inline| inline.add_mark(range.clone(), mark))
            }
            Op::RemoveMark { id, range, kind } => {
                let content = &block(id)?.content;
                let most = runs(content) + 2;
                self.runs_after(content, most, |inline| inline.remove_mark(range.clone(), *kind))
            }
            Op::RemoveBlock { .. } | Op::MoveBlock { .. } | Op::SetKind { .. } => Ok(()),
            _ => self.table_bounds(op),
        }
    }

    /// Refuses content past the ceiling on what a block taken in from
    /// another replica or from loaded bytes may hold. Its properties
    /// and tunes together may hold as many bytes as its text.
    pub(crate) fn ceiling(
        &self,
        content: &Content,
        props: &Props,
        tunes: &Props,
    ) -> Result<(), ModelError> {
        let limits = self.limits();
        if content.len() > limits.held_text_bytes() {
            Err(ModelError::Limit(TEXT))
        } else if runs(content) > limits.held_runs() {
            Err(ModelError::Limit(RUNS))
        } else if props.len().max(tunes.len()) > limits.held_props()
            || held_bytes(props, tunes) > limits.held_text_bytes()
        {
            Err(ModelError::Limit(PROPS))
        } else {
            Ok(())
        }
    }

    /// Makes the edit on a copy when it could take the text past the
    /// limit on runs, and refuses it when it does and adds runs.
    fn runs_after(
        &self,
        content: &Content,
        most: usize,
        edit: impl FnOnce(&mut InlineText) -> Result<(), ModelError>,
    ) -> Result<(), ModelError> {
        let Content::Inline(inline) = content else { return Ok(()) };
        runs_after(inline, self.limits().runs, most, edit, RUNS)
    }
}

/// Makes the edit on a copy of `inline` when it could take the text to
/// more than `most` runs past `limit`, and refuses it, naming `which`,
/// when it does and adds runs.
pub(crate) fn runs_after(
    inline: &InlineText,
    limit: usize,
    most: usize,
    edit: impl FnOnce(&mut InlineText) -> Result<(), ModelError>,
    which: &'static str,
) -> Result<(), ModelError> {
    if most <= limit {
        return Ok(());
    }
    let mut after = inline.clone();
    edit(&mut after)?;
    if after.runs().len() > limit && after.runs().len() > inline.runs().len() {
        Err(ModelError::Limit(which))
    } else {
        Ok(())
    }
}
