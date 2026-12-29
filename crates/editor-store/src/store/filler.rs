// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The empty paragraph the repairs add at the end of a document whose
//! last block takes no text. Two replicas that each add one at once
//! would end up with two after they sync. The commit that adds one
//! names it in its message, which travels with the commit, so a
//! replica can tell such a paragraph apart from one a person made.

use editor_model::{Block, BlockId, Op, kinds};
use loro::ID;

use super::Store;

/// How the message of a commit in which repairs added paragraphs at
/// the end of the document begins; the paragraphs' IDs follow.
const FILLER: &str = "sys:trailing-paragraph";

fn token(id: BlockId) -> String {
    format!("{:032x}", id.0)
}

impl Store {
    /// Names `filled`, the paragraphs repairs added at the end, in the
    /// next commit's message.
    pub(super) fn mark_filler(&self, filled: &[BlockId]) {
        if filled.is_empty() {
            return;
        }
        let ids: Vec<String> = filled.iter().map(|id| token(*id)).collect();
        self.doc.set_next_commit_message(&format!("{FILLER} {}", ids.join(" ")));
    }

    /// When the document ends with several empty paragraphs that
    /// repairs added, the removals of the ones this replica added,
    /// except the one with the lowest ID, which stays. Each replica
    /// removes only its own, while it is still empty here, so text
    /// typed into it elsewhere was typed into a block someone else
    /// may remove only as with any other edit made at once.
    pub(super) fn surplus_fillers(&self) -> Vec<Op> {
        let doc = &self.snapshot;
        let mut run = Vec::new();
        for id in doc.root().iter().rev() {
            match doc.get(*id).and_then(|block| self.filler_by(block)) {
                Some(peer) => run.push((*id, peer)),
                None => break,
            }
        }
        let Some(keep) = run.iter().map(|(id, _)| *id).min() else {
            return Vec::new();
        };
        let here = self.doc.peer_id();
        run.into_iter()
            .filter(|(id, peer)| *id != keep && *peer == here)
            .map(|(id, _)| Op::RemoveBlock { id })
            .collect()
    }

    /// The replica that added `block`, when it is an empty, plain
    /// paragraph that a repair added.
    fn filler_by(&self, block: &Block) -> Option<u64> {
        let empty = block.kind.is(kinds::PARAGRAPH)
            && block.props.is_empty()
            && block.tunes.is_empty()
            && block.children.is_empty()
            && block.content.is_empty();
        if !empty {
            return None;
        }
        let node = self.handles.get(&block.id)?.node;
        let change = self.doc.get_change(ID::new(node.peer, node.counter))?;
        let message = change.message?;
        let mut words = message.split(' ');
        let named = words.next() == Some(FILLER) && words.any(|word| word == token(block.id));
        named.then_some(node.peer)
    }
}
