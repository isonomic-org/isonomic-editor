// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The empty paragraph the repairs add at the end of a document whose
//! last block takes no text. Two replicas that each add one at once
//! would end up with two after they sync; the commit that adds one is
//! marked, so either replica can tell such paragraphs apart from ones
//! a person made, and keep only one.

use editor_model::{Block, Op, kinds};
use loro::ID;

use super::Store;

/// The message of a commit in which a repair added a paragraph at the
/// end of the document. Commit messages travel with the commits.
const FILLER: &str = "sys:trailing-paragraph";

impl Store {
    /// Marks the next commit as one that adds a trailing paragraph.
    pub(super) fn mark_filler(&self, filled: bool) {
        if filled {
            self.doc.set_next_commit_message(FILLER);
        }
    }

    /// The removals that leave one of the empty paragraphs at the end
    /// of the document that repairs added, when there are several: the
    /// one with the lowest ID stays. Every replica picks the same, so
    /// their removals agree.
    pub(super) fn surplus_fillers(&self) -> Vec<Op> {
        let doc = &self.snapshot;
        let mut run = Vec::new();
        for id in doc.root().iter().rev() {
            match doc.get(*id) {
                Some(block) if self.is_filler(block) => run.push(*id),
                _ => break,
            }
        }
        let Some(keep) = run.iter().min().copied() else {
            return Vec::new();
        };
        run.into_iter().filter(|id| *id != keep).map(|id| Op::RemoveBlock { id }).collect()
    }

    /// An empty, plain paragraph that a repair added.
    fn is_filler(&self, block: &Block) -> bool {
        let empty = block.kind.is(kinds::PARAGRAPH)
            && block.props.is_empty()
            && block.tunes.is_empty()
            && block.children.is_empty()
            && block.content.is_empty();
        empty
            && self.handles.get(&block.id).is_some_and(|handles| {
                let made = ID::new(handles.node.peer, handles.node.counter);
                self.doc.get_change(made).and_then(|change| change.message).as_deref()
                    == Some(FILLER)
            })
    }
}
