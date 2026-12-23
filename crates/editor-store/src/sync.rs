// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Live editing over any transport (B45).
//!
//! A [`SyncSession`] sits beside one replica's [`Store`] and keeps it in
//! step with every other replica that hears the same channel. It makes
//! and reads frames of bytes; the caller carries them, and the frames
//! may be lost, repeated or arrive in any order. Each frame a session
//! makes is for every other replica on the channel.
//!
//! Each session keeps the version every peer last reported, and sends
//! what is missing from it. Nothing depends on one message arriving: a
//! peer that does not report an update in time is sent it again, and a
//! session that learns of edits it has not got says hello, which asks
//! for them.
//!
//! The session reads no clock and holds no timer. The caller passes the
//! time in milliseconds, calls [`SyncSession::flush`] at most once per
//! drawn frame after an edit or a received frame, and otherwise at
//! [`SyncSession::next_flush`].

mod frames;

use std::collections::{BTreeMap, VecDeque};

use editor_model::Changes;
use loro::VersionVector;

use self::frames::{Message, Parts, Taken};
use crate::error::replication;
use crate::{Checkpoint, Store, StoreError};

/// The frame size to use where the transport names none.
pub const DEFAULT_FRAME_BUDGET: usize = 256 << 10;

/// The first wait before saying something again; each further wait is
/// twice as long, up to [`LONGEST_WAIT`]. Milliseconds, as below.
const WAIT: u64 = 1_000;
const LONGEST_WAIT: u64 = 16_000;
/// How often a session reports its version when nothing else does.
const BEAT: u64 = 15_000;
/// A peer not heard from for this long is forgotten.
const LOST: u64 = 50_000;
/// Peers kept track of. Those past it still receive, and are not
/// resent to on their own account.
const MOST_PEERS: usize = 1_024;

/// How a session stands with the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncState {
    /// It has said hello and waits for the first answer. With nobody
    /// there it stops waiting after the second hello.
    Connecting,
    /// In step, as far as it knows.
    Live,
    /// Edits known to exist have not arrived, a peer has not reported
    /// an update in time, or an update was too large to send.
    Behind,
}

/// What a received frame held for the caller to act on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Incoming {
    /// Bytes to merge with [`Store::import`]. The next flush reports
    /// how far the store then is.
    Update(Vec<u8>),
    /// Bytes for [`crate::Presence::receive`].
    Presence(Vec<u8>),
    /// A version another replica named.
    Checkpoint(Checkpoint),
    /// This replica joined, or lost its way: it has not got this
    /// replica's presence.
    Hello(u64),
    /// This replica left; its presence can go.
    Goodbye(u64),
}

struct PeerState {
    /// What it last said it has, as said.
    reported: VersionVector,
    /// What it has if everything sent arrived.
    sent: VersionVector,
    /// Since when it has not reported all of `sent`, or last got on.
    since: u64,
    wait: u64,
    heard: u64,
}

impl PeerState {
    fn waits(&self) -> bool {
        !self.reported.includes_vv(&self.sent)
    }
}

/// One replica's side of live editing; see the module's notes.
pub struct SyncSession {
    replica: u64,
    budget: usize,
    peers: BTreeMap<u64, PeerState>,
    parts: Parts,
    /// What has been put on the channel, by anyone.
    sent: VersionVector,
    /// Versions that updates of others brought everyone to.
    brought: Vec<VersionVector>,
    /// Frames of the update being sent, one a flush.
    update: VecDeque<Vec<u8>>,
    /// That update has more than one part.
    long: bool,
    /// Presence and checkpoints to send at the next flush.
    presence: Option<Vec<u8>>,
    checkpoints: Vec<Checkpoint>,
    ack: bool,
    /// When to say hello, and the wait after that.
    ask: Option<u64>,
    ask_wait: u64,
    damaged: bool,
    heard: bool,
    hellos: u32,
    /// When this replica last reported its version.
    reported: u64,
    /// The update that was too large to send, as what it was from and
    /// up to. It is not tried again until one of them changes.
    refused: Option<(VersionVector, VersionVector)>,
    most_message: usize,
}

/// A frame from `replica` that carries any bytes as its message, for
/// tests of what a hostile peer may say.
#[doc(hidden)]
pub fn raw_frame(replica: u64, message: &[u8]) -> Vec<u8> {
    frames::frame_of(replica, message)
}

impl SyncSession {
    /// A session for `store` at time `now`, whose frames are at most
    /// `frame_budget` bytes, or 1 KiB if that is more. What the store
    /// holds now is taken to be on the channel already; see
    /// [`SyncSession::since`]. The store must keep its replica number
    /// for as long as the session is used.
    pub fn new(store: &Store, frame_budget: usize, now: u64) -> Self {
        Self {
            replica: store.replica(),
            budget: frame_budget,
            peers: BTreeMap::new(),
            parts: Parts::default(),
            sent: store.doc.oplog_vv(),
            brought: Vec::new(),
            update: VecDeque::new(),
            long: false,
            presence: None,
            checkpoints: Vec::new(),
            ack: false,
            ask: Some(now),
            ask_wait: WAIT,
            damaged: false,
            heard: false,
            hellos: 0,
            reported: now,
            refused: None,
            most_message: frames::MOST_MESSAGE,
        }
    }

    /// Says what the channel itself already has, when it keeps updates
    /// and is behind this store: the first flush sends the rest, though
    /// nobody asks.
    pub fn since(mut self, version: &[u8]) -> Result<Self, StoreError> {
        self.sent = VersionVector::decode(version).map_err(replication)?;
        Ok(self)
    }

    /// Takes in a frame, and returns what it holds for the caller, if
    /// anything. Damaged frames and this replica's own are passed over.
    pub fn receive(&mut self, frame: &[u8], now: u64) -> Option<Incoming> {
        if frames::sender(frame) == Some(self.replica) {
            return None;
        }
        let (from, message) = match self.parts.take(frame, now) {
            Taken::Whole(from, message) => (from, message),
            Taken::Part => return None,
            Taken::Damaged => return self.damage(now),
        };
        match message {
            Message::Hello(version) => {
                let Ok(version) = VersionVector::decode(&version) else {
                    return self.damage(now);
                };
                // It may have lost what it once had: take its word.
                self.peers.remove(&from);
                self.report(from, version, now);
                self.ack = true;
                Some(Incoming::Hello(from))
            }
            Message::Ack(version) => {
                let Ok(version) = VersionVector::decode(&version) else {
                    return self.damage(now);
                };
                self.report(from, version, now);
                None
            }
            Message::Update { version, bytes } => {
                let Ok(version) = VersionVector::decode(&version) else {
                    return self.damage(now);
                };
                self.report(from, version.clone(), now);
                self.brought.push(version);
                self.ack = true;
                Some(Incoming::Update(bytes))
            }
            Message::Presence(bytes) => {
                if let Some(peer) = self.peers.get_mut(&from) {
                    peer.heard = now;
                }
                Some(Incoming::Presence(bytes))
            }
            Message::Checkpoint(bytes) => match Checkpoint::from_bytes(&bytes) {
                Some(checkpoint) => Some(Incoming::Checkpoint(checkpoint)),
                None => self.damage(now),
            },
            Message::Goodbye => {
                self.peers.remove(&from);
                Some(Incoming::Goodbye(from))
            }
        }
    }

    /// Takes in a frame as [`SyncSession::receive`] does, and merges an
    /// update into `store`. For a replica with nothing else to do with
    /// one, such as an agent's.
    pub fn receive_into(
        &mut self,
        store: &mut Store,
        frame: &[u8],
        now: u64,
    ) -> Result<(Option<Incoming>, Changes), StoreError> {
        match self.receive(frame, now) {
            Some(Incoming::Update(bytes)) => Ok((None, store.import(&bytes)?)),
            other => Ok((other, Changes::default())),
        }
    }

    /// Sends presence bytes with the next flush, after any update being
    /// sent and in place of any not sent yet. They are sent once: a
    /// lost one is made good by the next.
    pub fn send_presence(&mut self, bytes: Vec<u8>) {
        self.presence = Some(bytes);
    }

    /// Tells the others of a named version with the next flush, once.
    pub fn send_checkpoint(&mut self, checkpoint: Checkpoint) {
        self.checkpoints.push(checkpoint);
    }

    /// The frames to put on the channel now, in order. At most one of
    /// them carries a part of an update, so a large update is spread
    /// over as many flushes as it has parts, and edits made meanwhile
    /// are sent together after it.
    pub fn flush(&mut self, store: &Store, now: u64) -> Result<Vec<Vec<u8>>, StoreError> {
        let ours = store.doc.oplog_vv();
        self.settle(&ours, now);
        // First, so that when it fails nothing said once is lost.
        if self.update.is_empty() {
            self.next_update(store, &ours, now)?;
        }
        let mut out = Vec::new();
        if self.ask.is_some_and(|at| at <= now) {
            self.say(&Message::Hello(ours.encode()), &mut out);
            self.hellos = self.hellos.saturating_add(1);
            self.damaged = false;
            self.ask =
                (!self.heard || self.lacks(&ours)).then(|| now.saturating_add(self.ask_wait));
            self.ask_wait = (self.ask_wait * 2).min(LONGEST_WAIT);
            self.reported = now;
        }
        if self.ack || now.saturating_sub(self.reported) >= BEAT {
            self.say(&Message::Ack(ours.encode()), &mut out);
            self.ack = false;
            self.reported = now;
        }
        for checkpoint in std::mem::take(&mut self.checkpoints) {
            self.say(&Message::Checkpoint(checkpoint.as_bytes().to_vec()), &mut out);
        }
        if let Some(frame) = self.update.pop_front() {
            out.push(frame);
            if self.long && self.update.is_empty() {
                // The wait for an answer starts at the last part.
                self.peers.values_mut().for_each(|peer| peer.since = now);
            }
        }
        // After the text it may be in: a caret in text a peer has not
        // got is no caret there.
        if self.update.is_empty()
            && let Some(bytes) = self.presence.take()
        {
            self.say(&Message::Presence(bytes), &mut out);
        }
        Ok(out)
    }

    /// The frames that tell the others this replica leaves, so they stop
    /// waiting for it. Flush what is left first. When they are lost the
    /// others forget it in time.
    pub fn goodbye(&self) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        self.say(&Message::Goodbye, &mut out);
        out
    }

    /// When to flush next if nothing happens before: a time already
    /// past when there is something to send now.
    pub fn next_flush(&self, store: &Store) -> u64 {
        let ours = store.doc.oplog_vv();
        let waiting = self.ack
            || self.presence.is_some()
            || !self.checkpoints.is_empty()
            || !self.update.is_empty()
            || !self.brought.is_empty()
            || self.unsent(&ours).is_some();
        if waiting {
            return 0;
        }
        let peers = self.peers.values();
        let resend = peers.filter(|peer| peer.waits()).map(|peer| peer.since + peer.wait);
        (resend.min().into_iter())
            .chain(self.ask)
            .chain(self.parts.next_expiry())
            .fold(self.reported.saturating_add(BEAT), u64::min)
    }

    pub fn state(&self, store: &Store) -> SyncState {
        if !self.heard && self.hellos < 2 {
            return SyncState::Connecting;
        }
        let late = self.peers.values().any(|peer| peer.waits() && peer.wait > WAIT);
        if late || self.refused.is_some() || self.lacks(&store.doc.oplog_vv()) {
            return SyncState::Behind;
        }
        SyncState::Live
    }

    /// The replicas heard from lately.
    pub fn peers(&self) -> Vec<u64> {
        self.peers.keys().copied().collect()
    }

    /// The versions the peers last reported, for [`Store::compact`].
    pub fn known_versions(&self) -> Vec<Vec<u8>> {
        self.peers.values().map(|peer| peer.reported.encode()).collect()
    }

    fn damage(&mut self, now: u64) -> Option<Incoming> {
        self.damaged = true;
        let at = now.saturating_add(self.ask_wait);
        self.ask = Some(self.ask.map_or(at, |ask| ask.min(at)));
        None
    }

    /// Notes that `from` has `version`, whatever else it has.
    fn report(&mut self, from: u64, version: VersionVector, now: u64) {
        self.heard = true;
        if let Some(peer) = self.peers.get_mut(&from) {
            peer.heard = now;
            if !peer.reported.includes_vv(&version) {
                peer.reported.merge(&version);
                peer.sent.merge(&version);
                (peer.since, peer.wait) = (now, WAIT);
            }
        } else if self.peers.len() < MOST_PEERS {
            let sent = version.clone();
            let peer = PeerState { reported: version, sent, since: now, wait: WAIT, heard: now };
            self.peers.insert(from, peer);
        }
    }

    /// Whether a peer has edits that are not here.
    fn lacks(&self, ours: &VersionVector) -> bool {
        self.peers.values().any(|peer| !ours.includes_vv(&peer.reported))
    }

    /// Brings what the session knows up to `now`.
    fn settle(&mut self, ours: &VersionVector, now: u64) {
        self.peers.retain(|_, peer| now.saturating_sub(peer.heard) < LOST);
        // An update on the channel is taken to have reached everyone,
        // so it is not passed on; whoever missed it reports less. Only
        // what is here counts, whatever its sender said it had.
        for version in std::mem::take(&mut self.brought) {
            let version = version.intersection(ours);
            self.sent.merge(&version);
            for peer in self.peers.values_mut() {
                if !peer.waits() {
                    peer.since = now;
                }
                peer.sent.merge(&version);
            }
        }
        if self.update.is_empty() {
            for peer in self.peers.values_mut() {
                if peer.waits() && now.saturating_sub(peer.since) >= peer.wait {
                    peer.sent = peer.reported.clone();
                    peer.since = now;
                    peer.wait = (peer.wait * 2).min(LONGEST_WAIT);
                }
            }
        }
        if self.parts.expire(now) {
            self.damage(now);
        }
        if self.lacks(ours) {
            self.ask.get_or_insert(now.saturating_add(WAIT));
        } else if self.heard && self.hellos > 0 && !self.damaged {
            (self.ask, self.ask_wait) = (None, WAIT);
        }
        // What is missing may be on its way in parts.
        if let (Some(ask), Some(latest)) = (self.ask, self.parts.latest())
            && self.heard
        {
            self.ask = Some(ask.max(latest.saturating_add(WAIT)));
        }
    }

    /// What everyone on the channel has, if all that was sent arrived.
    fn base(&self, ours: &VersionVector) -> VersionVector {
        let sent = ours.intersection(&self.sent);
        self.peers.values().fold(sent, |base, peer| base.intersection(&peer.sent))
    }

    /// Makes the frames of the next update, if anyone is missing edits.
    fn next_update(
        &mut self,
        store: &Store,
        ours: &VersionVector,
        now: u64,
    ) -> Result<(), StoreError> {
        if self.base(ours).includes_vv(ours) {
            self.refused = None;
        }
        let Some(base) = self.unsent(ours) else { return Ok(()) };
        let update = Message::Update { version: ours.encode(), bytes: store.export_from(&base)? };
        let frames = update.frames(self.replica, self.budget, self.most_message);
        let Some(frames) = frames else {
            self.refused = Some((base, ours.clone()));
            return Ok(());
        };
        self.refused = None;
        self.sent.merge(ours);
        for peer in self.peers.values_mut() {
            if !peer.waits() {
                peer.since = now;
            }
            peer.sent.merge(ours);
        }
        self.long = frames.len() > 1;
        self.update = frames.into();
        Ok(())
    }

    /// The version to send from, when someone is missing edits and the
    /// update was not found too large already.
    fn unsent(&self, ours: &VersionVector) -> Option<VersionVector> {
        let base = self.base(ours);
        let refused = self.refused.as_ref().is_some_and(|(from, to)| *from == base && to == ours);
        (!refused && !base.includes_vv(ours)).then_some(base)
    }

    fn say(&self, message: &Message, out: &mut Vec<Vec<u8>>) {
        out.extend(
            message.frames(self.replica, self.budget, self.most_message).unwrap_or_default(),
        );
    }
}

#[cfg(test)]
mod tests;
