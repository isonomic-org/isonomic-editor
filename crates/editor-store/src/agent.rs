// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An agent's editing session (B14).
//!
//! An agent edits through its own replica of the document, so its
//! edits are attributed to that replica and undone apart from the
//! person's: the person's undo passes over them as it passes over any
//! other replica's, and the agent's undo takes back only its own. The
//! session's typed tools are the agent's whole interface; each one is
//! one transaction with the [`Intent::Agent`] intent, and a stream of
//! text is one undo step however many pieces it arrives in.

use editor_model::{
    BlockDraft, BlockId, Changes, Document, IdSource, InlineText, Intent, ModelError, Op, Position,
    Transaction,
};

use crate::{Anchor, Store, StoreError, Undone};

/// One agent's session: a named replica and the stream it is writing.
pub struct AgentSession {
    name: String,
    store: Store,
    stream: Option<Stream>,
}

/// Where a stream writes next, and whether a piece has gone in yet.
struct Stream {
    at: Anchor,
    started: bool,
}

impl AgentSession {
    /// Starts a session named `name` on a new replica of `from`.
    /// `replica` must be unique among the replicas that will ever edit
    /// the document; the session's edits are attributed to it.
    pub fn start(name: &str, from: &Store, replica: u64) -> Result<Self, StoreError> {
        Ok(Self { name: name.to_owned(), store: from.fork(replica)?, stream: None })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// The replica the session's edits are attributed to.
    pub fn replica(&self) -> u64 {
        self.store.replica()
    }

    /// The document as the agent sees it now.
    pub fn read(&self) -> Document {
        self.store.snapshot()
    }

    /// The session's replica, to read anchors, versions and updates.
    pub fn store(&self) -> &Store {
        &self.store
    }

    /// The session's replica, to set a normalizer on.
    pub fn store_mut(&mut self) -> &mut Store {
        &mut self.store
    }

    /// Applies a transaction as the agent, whatever intent it names.
    /// It is its own undo step and ends any stream.
    pub fn apply(&mut self, tx: &Transaction) -> Result<Changes, StoreError> {
        self.stream = None;
        let tx = Transaction { intent: Intent::Agent, ..tx.clone() };
        self.store.apply(&tx, None)
    }

    /// Inserts a block of `kind` with `text` under `parent` (the root
    /// when `None`) at `index`, and returns its ID.
    pub fn insert_block(
        &mut self,
        parent: Option<BlockId>,
        index: usize,
        kind: &str,
        text: InlineText,
    ) -> Result<BlockId, StoreError> {
        let id = self.store.ids().next_id();
        let block = BlockDraft::new(id, kind).text(text);
        self.apply(&Transaction::new(Intent::Agent).op(Op::InsertBlock { parent, index, block }))?;
        Ok(id)
    }

    /// Replaces a byte range of a block's text.
    pub fn replace_text(
        &mut self,
        block: BlockId,
        range: std::ops::Range<usize>,
        with: InlineText,
    ) -> Result<Changes, StoreError> {
        self.apply(&Transaction::new(Intent::Agent).op(Op::ReplaceText { id: block, range, with }))
    }

    pub fn remove_block(&mut self, id: BlockId) -> Result<Changes, StoreError> {
        self.apply(&Transaction::new(Intent::Agent).op(Op::RemoveBlock { id }))
    }

    pub fn set_kind(&mut self, id: BlockId, kind: &str) -> Result<Changes, StoreError> {
        let kind = editor_model::BlockKind::new(kind);
        self.apply(&Transaction::new(Intent::Agent).op(Op::SetKind { id, kind }))
    }

    /// Starts a stream of text at `at`. Pieces written with
    /// [`AgentSession::stream`] go in one after another from there and
    /// are one undo step together, until [`AgentSession::end_stream`]
    /// or any other edit of the session. The place follows other
    /// replicas' edits.
    pub fn begin_stream(&mut self, at: Position) -> Result<(), StoreError> {
        let anchor = self.store.anchor(at).ok_or(StoreError::Model(ModelError::BadRange))?;
        self.stream = Some(Stream { at: anchor, started: false });
        Ok(())
    }

    /// Writes the next piece of the stream. An empty piece changes
    /// nothing. Fails when no stream is open or its block is gone.
    pub fn stream(&mut self, piece: &str) -> Result<Changes, StoreError> {
        let Some(mut stream) = self.stream.take() else {
            return Err(StoreError::Model(ModelError::BadRange));
        };
        let block = stream.at.block();
        let Some(at) = self.store.resolve(&stream.at) else {
            return Err(StoreError::Model(ModelError::UnknownBlock(block)));
        };
        if piece.is_empty() {
            self.stream = Some(stream);
            return Ok(Changes::default());
        }
        let tx = Transaction::new(Intent::Agent).op(Op::ReplaceText {
            id: at.block,
            range: at.offset..at.offset,
            with: InlineText::plain(piece),
        });
        self.store.join_next(stream.started);
        let changes = match self.store.apply(&tx, None) {
            Ok(changes) => changes,
            Err(error) => {
                self.store.join_next(false);
                self.stream = Some(stream);
                return Err(error);
            }
        };
        stream.started = true;
        let next = Position::new(at.block, at.offset + piece.len()).with_affinity(at.affinity);
        // The end of what was written is a grapheme boundary unless the
        // piece joined the text after it; then the stream goes on from
        // the next boundary.
        if let Some(anchor) = anchor_from(&self.store, next) {
            stream.at = anchor;
        }
        self.stream = Some(stream);
        Ok(changes)
    }

    /// Ends the stream. `false` when none was open.
    pub fn end_stream(&mut self) -> bool {
        self.stream.take().is_some()
    }

    /// Where the stream writes next, while one is open.
    pub fn stream_position(&self) -> Option<Position> {
        self.store.resolve(&self.stream.as_ref()?.at)
    }

    /// Takes back the agent's last step, and only the agent's.
    pub fn undo(&mut self) -> Option<Undone> {
        self.stream = None;
        self.store.undo()
    }

    pub fn redo(&mut self) -> Option<Undone> {
        self.stream = None;
        self.store.redo()
    }

    /// Takes in what `other` has that the session has not.
    pub fn pull(&mut self, other: &Store) -> Result<Changes, StoreError> {
        let bytes = other.export_since(&self.store.version())?;
        self.store.import(&bytes)
    }

    /// Gives `other` what the session has that it has not.
    pub fn push(&self, other: &mut Store) -> Result<Changes, StoreError> {
        let bytes = self.store.export_since(&other.version())?;
        other.import(&bytes)
    }
}

/// An anchor at `at`, or at the first grapheme boundary after it.
fn anchor_from(store: &Store, at: Position) -> Option<Anchor> {
    let doc = store.snapshot();
    let text = doc.get(at.block)?.content.text();
    let offset = (at.offset..=text.len()).find(|&i| editor_model::is_grapheme_boundary(text, i))?;
    store.anchor(Position::new(at.block, offset).with_affinity(at.affinity))
}
