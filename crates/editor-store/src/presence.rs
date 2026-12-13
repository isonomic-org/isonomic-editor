// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Other people's carets and selections (presence).
//!
//! Presence travels beside the document, as bytes the host sends with
//! its own events; it is never written to the document and leaves the
//! replicated history as it is. Each update carries the sender's
//! selection as anchors, so it lands in the same text on every replica
//! whatever was edited in between. Time is whatever clock the caller
//! passes in, in milliseconds; the store keeps none.
//!
//! The byte form, version 1, integers little-endian:
//!
//! | Bytes | Field |
//! |---|---|
//! | 1 | version, `1` |
//! | 8 | replica |
//! | 8 | sequence number; a lower one than the last seen is stale |
//! | 2 | length `n` of the name, at most 256 |
//! | n | the name in UTF-8 |
//! | 1 | selection: `0` none, `1` text, `2` blocks |
//!
//! A text selection follows as two anchors (anchor, then head), each a
//! 4-byte length and the anchor's bytes; a block selection as a 4-byte
//! count, at most 10,000, and 16 bytes per block ID. Nothing may follow.

use std::collections::BTreeMap;

use editor_model::{BlockId, Selection};

use crate::{Anchor, Store};

const VERSION: u8 = 1;
const MAX_NAME: usize = 256;
const MAX_BLOCKS: usize = 10_000;
const MAX_ANCHOR: usize = 8192;

/// Where a peer's selection is, as anchors.
#[derive(Clone, Debug)]
enum Held {
    None,
    Text(Box<(Anchor, Anchor)>),
    Blocks(Vec<BlockId>),
}

/// One update of a peer's presence, read from bytes.
#[derive(Clone, Debug)]
struct PresenceUpdate {
    replica: u64,
    seq: u64,
    name: String,
    held: Held,
}

/// A peer's selection where it is now in this replica's document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Peer {
    pub replica: u64,
    pub name: String,
    /// `None` when the peer has no selection, or its text is gone.
    pub selection: Option<Selection>,
}

struct Entry {
    update: PresenceUpdate,
    seen: u64,
}

/// The peers whose presence this replica knows.
#[derive(Default)]
pub struct Presence {
    peers: BTreeMap<u64, Entry>,
}

impl Presence {
    pub fn new() -> Self {
        Self::default()
    }

    /// The bytes that tell other replicas where this replica's person
    /// is. `seq` must grow with each update the person sends.
    pub fn encode(store: &Store, name: &str, seq: u64, selection: Option<&Selection>) -> Vec<u8> {
        let mut name = name.to_owned();
        while name.len() > MAX_NAME {
            name.pop();
        }
        let mut out = vec![VERSION];
        out.extend_from_slice(&store.replica().to_le_bytes());
        out.extend_from_slice(&seq.to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        match held(store, selection) {
            Held::None => out.push(0),
            Held::Text(ends) => {
                out.push(1);
                let (anchor, head) = *ends;
                for anchor in [anchor, head] {
                    let bytes = anchor.encode();
                    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
                    out.extend_from_slice(&bytes);
                }
            }
            Held::Blocks(ids) => {
                out.push(2);
                out.extend_from_slice(&(ids.len() as u32).to_le_bytes());
                for id in ids {
                    out.extend_from_slice(&id.0.to_le_bytes());
                }
            }
        }
        out
    }

    /// Takes in an update from another replica at time `now`. `false`
    /// when the bytes are damaged, come from this replica, or are older
    /// than the last update from the same replica; nothing changes then.
    pub fn receive(&mut self, store: &Store, bytes: &[u8], now: u64) -> bool {
        let Some(update) = decode(store, bytes) else { return false };
        if update.replica == store.replica() {
            return false;
        }
        if let Some(entry) = self.peers.get(&update.replica)
            && entry.update.seq >= update.seq
        {
            return false;
        }
        self.peers.insert(update.replica, Entry { update, seen: now });
        true
    }

    /// Forgets a peer, when it leaves. `false` when it was not known.
    pub fn remove(&mut self, replica: u64) -> bool {
        self.peers.remove(&replica).is_some()
    }

    /// Forgets every peer not heard from in the `timeout` milliseconds
    /// before `now`, and returns them.
    pub fn expire(&mut self, now: u64, timeout: u64) -> Vec<u64> {
        let gone: Vec<u64> = (self.peers.iter())
            .filter(|(_, entry)| now.saturating_sub(entry.seen) > timeout)
            .map(|(replica, _)| *replica)
            .collect();
        for replica in &gone {
            self.peers.remove(replica);
        }
        gone
    }

    /// Every known peer, by replica, with its selection where it is in
    /// `store` now. Blocks that are gone are left out of a block
    /// selection; a text end that is gone leaves no selection.
    pub fn peers(&self, store: &Store) -> Vec<Peer> {
        let doc = store.snapshot();
        (self.peers.values())
            .map(|entry| {
                let update = &entry.update;
                let selection = match &update.held {
                    Held::None => None,
                    Held::Text(ends) => {
                        match (store.resolve(&ends.0), store.resolve(&ends.1)) {
                            (Some(anchor), Some(head)) => Some(Selection::Text { anchor, head }),
                            _ => None,
                        }
                    }
                    Held::Blocks(ids) => {
                        let ids: Vec<BlockId> =
                            ids.iter().copied().filter(|id| doc.get(*id).is_some()).collect();
                        (!ids.is_empty()).then_some(Selection::Blocks(ids))
                    }
                };
                Peer { replica: update.replica, name: update.name.clone(), selection }
            })
            .collect()
    }

    pub fn len(&self) -> usize {
        self.peers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.peers.is_empty()
    }
}

/// A selection as anchors. A cell selection, or text whose ends cannot
/// be anchored, is sent as none.
fn held(store: &Store, selection: Option<&Selection>) -> Held {
    match selection {
        Some(Selection::Text { anchor, head }) => {
            match (store.anchor(*anchor), store.anchor(*head)) {
                (Some(anchor), Some(head)) => Held::Text(Box::new((anchor, head))),
                _ => Held::None,
            }
        }
        Some(Selection::Blocks(ids)) => {
            Held::Blocks(ids.iter().copied().take(MAX_BLOCKS).collect())
        }
        _ => Held::None,
    }
}

fn decode(store: &Store, bytes: &[u8]) -> Option<PresenceUpdate> {
    let mut r = Reader(bytes);
    if r.take(1)?[0] != VERSION {
        return None;
    }
    let replica = r.u64()?;
    let seq = r.u64()?;
    let name_len = u16::from_le_bytes(r.take(2)?.try_into().ok()?) as usize;
    if name_len > MAX_NAME {
        return None;
    }
    let name = std::str::from_utf8(r.take(name_len)?).ok()?.to_owned();
    let held = match r.take(1)?[0] {
        0 => Held::None,
        1 => {
            let mut ends = Vec::with_capacity(2);
            for _ in 0..2 {
                let len = r.u32()? as usize;
                if len > MAX_ANCHOR {
                    return None;
                }
                ends.push(store.decode_anchor(r.take(len)?));
            }
            // An end this replica cannot place (its block is not here,
            // or the bytes are bent) leaves the peer with no selection.
            match (ends.pop().flatten(), ends.pop().flatten()) {
                (Some(head), Some(anchor)) => Held::Text(Box::new((anchor, head))),
                _ => Held::None,
            }
        }
        2 => {
            let count = r.u32()? as usize;
            if count > MAX_BLOCKS {
                return None;
            }
            let mut ids = Vec::with_capacity(count);
            for _ in 0..count {
                ids.push(BlockId(u128::from_le_bytes(r.take(16)?.try_into().ok()?)));
            }
            Held::Blocks(ids)
        }
        _ => return None,
    };
    if !r.0.is_empty() {
        return None;
    }
    Some(PresenceUpdate { replica, seq, name, held })
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.0.len() < n {
            return None;
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Some(head)
    }

    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
}
