// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Comment threads (B20), stored beside the document and never in it.
//!
//! A thread is on a range of text, held as two anchors, or on a whole
//! block. Threads are their own replicated record: they sync between
//! replicas with [`Comments::version`], [`Comments::export_since`] and
//! [`Comments::import`] as the document does, and starting, answering,
//! resolving, reopening or deleting one never edits the document.
//! Times are the caller's clock, in milliseconds.

use editor_model::{BlockId, ModelError, Position};
use loro::{ExportMode, LoroDoc, LoroList, LoroMap, LoroValue, VersionVector};

use crate::error::replication;
use crate::{Store, StoreError};

const THREADS: &str = "threads";
/// The most bytes in a message's text, and in an author's name.
pub const MOST_COMMENT_BYTES: usize = 16 * 1024;
pub const MOST_AUTHOR_BYTES: usize = 256;
/// The most messages one thread holds.
pub const MOST_MESSAGES: usize = 1000;

/// A thread's ID: the replica that started it and a count of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ThreadId(pub u128);

impl ThreadId {
    fn key(self) -> String {
        format!("{:032x}", self.0)
    }

    fn parse(key: &str) -> Option<Self> {
        (key.len() == 32).then(|| u128::from_str_radix(key, 16).ok().map(Self)).flatten()
    }
}

/// What a thread is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// A range of text, from `start` to `end`, where it is now; `None`
    /// when its text is gone from the document.
    Range(Option<(Position, Position)>),
    Block(BlockId),
}

/// One message of a thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub author: String,
    pub text: String,
    /// When it was written, by the writer's clock.
    pub at: u64,
}

/// A thread, as it is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thread {
    pub id: ThreadId,
    /// The block the thread was started in.
    pub block: BlockId,
    pub target: Target,
    pub resolved: bool,
    pub messages: Vec<Message>,
}

/// The comment threads of one document.
pub struct Comments {
    doc: LoroDoc,
    next: u64,
}

impl Comments {
    /// No threads. `replica` must be unique among the replicas that
    /// will ever edit them, as for the document.
    pub fn new(replica: u64) -> Self {
        let doc = LoroDoc::new();
        let _ = doc.set_peer_id(replica);
        Self { doc, next: 1 }
    }

    /// Threads from bytes written by [`Comments::export_snapshot`] or
    /// [`Comments::export_since`].
    pub fn open(replica: u64, bytes: &[u8]) -> Result<Self, StoreError> {
        let mut comments = Self::new(replica);
        comments.import(bytes)?;
        Ok(comments)
    }

    fn threads_map(&self) -> LoroMap {
        self.doc.get_map(THREADS)
    }

    fn next_id(&mut self) -> ThreadId {
        let id = ThreadId(((self.doc.peer_id() as u128) << 64) | self.next as u128);
        self.next += 1;
        id
    }

    /// Starts a thread on the text from `start` to `end` with its first
    /// message. Fails when either end is not on text of `store`, or
    /// the end comes before the start.
    pub fn start(
        &mut self,
        store: &Store,
        start: Position,
        end: Position,
        message: Message,
    ) -> Result<ThreadId, StoreError> {
        let (Some(from), Some(to)) = (store.anchor(start), store.anchor(end)) else {
            return Err(ModelError::BadRange.into());
        };
        let flat = store.snapshot().flat();
        let order = |id: BlockId| flat.iter().position(|b| *b == id);
        if order(start.block) > order(end.block)
            || (start.block == end.block && start.offset > end.offset)
        {
            return Err(ModelError::BadRange.into());
        }
        self.write(start.block, Some((from.encode(), to.encode())), message)
    }

    /// Starts a thread on a whole block with its first message.
    pub fn start_on_block(
        &mut self,
        store: &Store,
        block: BlockId,
        message: Message,
    ) -> Result<ThreadId, StoreError> {
        store.snapshot().get(block).ok_or(ModelError::UnknownBlock(block))?;
        self.write(block, None, message)
    }

    fn write(
        &mut self,
        block: BlockId,
        range: Option<(Vec<u8>, Vec<u8>)>,
        message: Message,
    ) -> Result<ThreadId, StoreError> {
        check(&message)?;
        let id = self.next_id();
        let thread = self.threads_map().insert_container(&id.key(), LoroMap::new());
        let thread = thread.map_err(replication)?;
        let written = (|| {
            thread.insert("block", format!("{:032x}", block.0))?;
            if let Some((from, to)) = range {
                thread.insert("start", from)?;
                thread.insert("end", to)?;
            }
            thread.insert("resolved", false)?;
            thread.insert("deleted", false)?;
            let messages = thread.insert_container("messages", LoroList::new())?;
            push(&messages, &message)
        })();
        written.map_err(replication)?;
        self.doc.commit();
        Ok(id)
    }

    /// Adds a message to a thread, resolved or not.
    pub fn reply(&mut self, id: ThreadId, message: Message) -> Result<(), StoreError> {
        check(&message)?;
        let thread = self.live(id)?;
        let Some(loro::ValueOrContainer::Container(loro::Container::List(messages))) =
            thread.get("messages")
        else {
            return Err(StoreError::Replication("thread has no messages".into()));
        };
        if messages.len() >= MOST_MESSAGES {
            return Err(ModelError::Limit("messages per thread").into());
        }
        push(&messages, &message).map_err(replication)?;
        self.doc.commit();
        Ok(())
    }

    /// Marks a thread resolved, or reopens it. The document is not
    /// touched either way.
    pub fn set_resolved(&mut self, id: ThreadId, resolved: bool) -> Result<(), StoreError> {
        self.live(id)?.insert("resolved", resolved).map_err(replication)?;
        self.doc.commit();
        Ok(())
    }

    /// Deletes a thread. It is gone from [`Comments::threads`] on every
    /// replica once synced; its ID is never used again.
    pub fn delete(&mut self, id: ThreadId) -> Result<(), StoreError> {
        self.live(id)?.insert("deleted", true).map_err(replication)?;
        self.doc.commit();
        Ok(())
    }

    fn live(&self, id: ThreadId) -> Result<LoroMap, StoreError> {
        match self.threads_map().get(&id.key()) {
            Some(loro::ValueOrContainer::Container(loro::Container::Map(thread)))
                if !matches!(
                    thread.get("deleted"),
                    Some(loro::ValueOrContainer::Value(LoroValue::Bool(true)))
                ) =>
            {
                Ok(thread)
            }
            _ => Err(StoreError::Replication(format!("no thread {:032x}", id.0))),
        }
    }

    /// One thread, where it is now in `store`.
    pub fn thread(&self, id: ThreadId, store: &Store) -> Option<Thread> {
        self.threads(store).into_iter().find(|thread| thread.id == id)
    }

    /// Every thread not deleted, by ID, each on its text where it is
    /// now in `store`. Damaged entries are left out.
    pub fn threads(&self, store: &Store) -> Vec<Thread> {
        let LoroValue::Map(all) = self.threads_map().get_deep_value() else { return Vec::new() };
        let mut out: Vec<Thread> = (all.iter())
            .filter_map(|(key, value)| read_thread(ThreadId::parse(key)?, value, store))
            .collect();
        out.sort_by_key(|thread| thread.id);
        out
    }

    /// The threads on a block or on text in it, resolved ones included.
    pub fn threads_in(&self, block: BlockId, store: &Store) -> Vec<Thread> {
        (self.threads(store).into_iter())
            .filter(|thread| match &thread.target {
                Target::Block(id) => *id == block,
                Target::Range(Some((from, to))) => from.block == block || to.block == block,
                Target::Range(None) => false,
            })
            .collect()
    }

    pub fn export_snapshot(&self) -> Result<Vec<u8>, StoreError> {
        self.doc.export(ExportMode::Snapshot).map_err(replication)
    }

    pub fn version(&self) -> Vec<u8> {
        self.doc.oplog_vv().encode()
    }

    pub fn export_since(&self, version: &[u8]) -> Result<Vec<u8>, StoreError> {
        let version = VersionVector::decode(version).map_err(replication)?;
        self.doc.export(ExportMode::updates(&version)).map_err(replication)
    }

    /// Merges threads from another replica.
    pub fn import(&mut self, bytes: &[u8]) -> Result<(), StoreError> {
        self.doc.import(bytes).map_err(replication)?;
        // IDs this replica gave out before, perhaps on an earlier run,
        // stay taken.
        let replica = self.doc.peer_id() as u128;
        if let LoroValue::Map(all) = self.threads_map().get_deep_value() {
            for key in all.keys() {
                if let Some(id) = ThreadId::parse(key)
                    && id.0 >> 64 == replica
                {
                    self.next = self.next.max(id.0 as u64 + 1);
                }
            }
        }
        Ok(())
    }
}

fn check(message: &Message) -> Result<(), StoreError> {
    if message.text.len() > MOST_COMMENT_BYTES {
        return Err(ModelError::Limit("comment bytes").into());
    }
    if message.author.len() > MOST_AUTHOR_BYTES {
        return Err(ModelError::Limit("comment author bytes").into());
    }
    Ok(())
}

fn push(messages: &LoroList, message: &Message) -> loro::LoroResult<()> {
    let entry = messages.push_container(LoroMap::new())?;
    entry.insert("author", message.author.as_str())?;
    entry.insert("text", message.text.as_str())?;
    entry.insert("at", message.at as i64)?;
    Ok(())
}

fn read_thread(id: ThreadId, value: &LoroValue, store: &Store) -> Option<Thread> {
    let LoroValue::Map(map) = value else { return None };
    if matches!(map.get("deleted"), Some(LoroValue::Bool(true))) {
        return None;
    }
    let LoroValue::String(block) = map.get("block")? else { return None };
    let block = BlockId(u128::from_str_radix(block, 16).ok()?);
    let resolved = matches!(map.get("resolved"), Some(LoroValue::Bool(true)));
    let target = match (map.get("start"), map.get("end")) {
        (Some(LoroValue::Binary(from)), Some(LoroValue::Binary(to))) => {
            let place = |bytes: &[u8]| store.resolve(&store.decode_anchor(bytes)?);
            Target::Range(place(from).zip(place(to)))
        }
        _ => Target::Block(block),
    };
    let messages = match map.get("messages") {
        Some(LoroValue::List(items)) => items.iter().filter_map(read_message).collect(),
        _ => Vec::new(),
    };
    Some(Thread { id, block, target, resolved, messages })
}

fn read_message(value: &LoroValue) -> Option<Message> {
    let LoroValue::Map(map) = value else { return None };
    let text = |key: &str| match map.get(key) {
        Some(LoroValue::String(text)) => Some(text.to_string()),
        _ => None,
    };
    let at = match map.get("at") {
        Some(LoroValue::I64(at)) => (*at).max(0) as u64,
        _ => 0,
    };
    Some(Message { author: text("author")?, text: text("text")?, at })
}
