// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The change feed (B20): every change summary the store makes, in
//! commit order, for consumers that keep something derived from the
//! document (an index, an outline, backlinks, a word count) up to date
//! without reading the whole document again.
//!
//! A [`Feed`] is a queue the store fills and its owner drains when it
//! likes. A consumer that falls more than its capacity behind gets one
//! [`FeedItem::Resync`] in place of what it missed, and reads the
//! snapshot again. Dropping a feed unsubscribes it.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, Weak};

use editor_model::{BlockId, Changes, Intent};

/// The most items a feed holds before it is told to read again.
pub const DEFAULT_CAPACITY: usize = 10_000;

/// What made a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// A transaction applied on this replica, with its intent.
    Local(Intent),
    /// A transaction applied on this replica as no undo step: what a
    /// new or loaded document starts with.
    Unrecorded,
    Undo,
    Redo,
    /// Updates from other replicas, and the repairs they called for.
    Remote,
}

/// One change summary.
#[derive(Clone, Debug, PartialEq)]
pub struct ChangeEvent {
    /// Counts the non-empty changes of this store from 1, in commit
    /// order, whether or not a feed was there to take them.
    pub seq: u64,
    pub origin: Origin,
    /// The replicas whose edits these are: this one for a local
    /// change, undo or redo, and for a remote one every replica that
    /// sent something new.
    pub replicas: Vec<u64>,
    pub changes: Changes,
}

impl ChangeEvent {
    /// Every block the change added, removed, moved or changed, each
    /// once, in that order.
    pub fn blocks(&self) -> Vec<BlockId> {
        let c = &self.changes;
        let mut out: Vec<BlockId> = Vec::new();
        for id in c.added.iter().chain(&c.removed).chain(&c.moved).chain(&c.changed) {
            if !out.contains(id) {
                out.push(*id);
            }
        }
        out
    }
}

/// An item of a feed.
#[derive(Clone, Debug, PartialEq)]
pub enum FeedItem {
    Change(Box<ChangeEvent>),
    /// Items were dropped because the feed was full: read the snapshot
    /// again. Later items follow on from the snapshot of that moment.
    Resync,
}

struct Queue {
    items: VecDeque<FeedItem>,
    capacity: usize,
}

/// One subscriber's queue of change summaries.
pub struct Feed {
    queue: Arc<Mutex<Queue>>,
}

impl Feed {
    /// Takes every item queued so far, oldest first.
    pub fn drain(&self) -> Vec<FeedItem> {
        match self.queue.lock() {
            Ok(mut queue) => queue.items.drain(..).collect(),
            Err(poisoned) => poisoned.into_inner().items.drain(..).collect(),
        }
    }

    /// How many items wait.
    pub fn len(&self) -> usize {
        self.queue.lock().map_or(0, |queue| queue.items.len())
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// The store's subscribers.
#[derive(Default)]
pub(crate) struct Feeds {
    subscribers: Vec<Weak<Mutex<Queue>>>,
    seq: u64,
}

impl Feeds {
    pub(crate) fn subscribe(&mut self, capacity: usize) -> Feed {
        let queue =
            Arc::new(Mutex::new(Queue { items: VecDeque::new(), capacity: capacity.max(1) }));
        self.subscribers.push(Arc::downgrade(&queue));
        Feed { queue }
    }

    /// Queues a summary for every live subscriber. An empty one is not
    /// published. A subscriber whose lock was poisoned is dropped.
    pub(crate) fn publish(&mut self, origin: Origin, replicas: Vec<u64>, changes: &Changes) {
        if changes.is_empty() {
            return;
        }
        self.seq += 1;
        self.subscribers.retain(|weak| weak.strong_count() > 0);
        if self.subscribers.is_empty() {
            return;
        }
        let event = ChangeEvent { seq: self.seq, origin, replicas, changes: changes.clone() };
        self.subscribers.retain(|weak| {
            let Some(queue) = weak.upgrade() else { return false };
            let Ok(mut queue) = queue.lock() else { return false };
            if queue.items.len() >= queue.capacity {
                queue.items.clear();
                queue.items.push_back(FeedItem::Resync);
            } else {
                queue.items.push_back(FeedItem::Change(Box::new(event.clone())));
            }
            true
        });
    }
}
