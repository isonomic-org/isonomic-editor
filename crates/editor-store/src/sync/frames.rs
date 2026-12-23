// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Messages between sync sessions, and the frames that carry them.
//!
//! A message is cut into frames no larger than the wire takes and put
//! back together from them, in whatever order they arrive. The byte
//! form of a frame, version 1, integers little-endian:
//!
//! | Bytes | Field |
//! |---|---|
//! | 1 | version, `1` |
//! | 8 | the sending replica |
//! | 8 | message ID: the FNV-1a hash of the whole message |
//! | 4 | which part this is, from 0 |
//! | 4 | how many parts the message has, 1 to 70,000 |
//! | rest | the part; empty only in a message of one part |
//!
//! The ID is checked once the parts are together, so a damaged part, or
//! parts of two messages, never pass for a message. A message sent
//! again has the same ID, so its parts fill what the first lost.
//!
//! The first byte of a message says what follows it: `0` hello and `1`
//! ack, a version; `2` update, the 4-byte length of the sender's
//! version, the version, and the update; `3` presence and `4`
//! checkpoint, their own bytes; `5` goodbye, nothing.

use std::collections::BTreeMap;

const VERSION: u8 = 1;
const HEADER: usize = 25;
/// The smallest frame a message is cut to, whatever the wire asks.
const LEAST_FRAME: usize = 1024;
const MOST_PARTS: usize = 70_000;
/// The longest message sent or taken in.
pub(super) const MOST_MESSAGE: usize = 64 << 20;
/// Unfinished messages held for one sender.
const MOST_SETS: usize = 4;
/// Bytes held for all unfinished messages, counting [`PART_COST`] more
/// for each part.
const MOST_HELD: usize = 128 << 20;
const PART_COST: usize = 64;
/// How long an unfinished message waits for its next part, in
/// milliseconds.
const SET_LIFE: u64 = 5_000;

/// What one session says to the others.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Message {
    Hello(Vec<u8>),
    Ack(Vec<u8>),
    Update { version: Vec<u8>, bytes: Vec<u8> },
    Presence(Vec<u8>),
    Checkpoint(Vec<u8>),
    Goodbye,
}

impl Message {
    fn encode(&self) -> Vec<u8> {
        let (kind, body) = match self {
            Self::Hello(version) => (0, version),
            Self::Ack(version) => (1, version),
            Self::Update { version, bytes } => {
                let mut out = Vec::with_capacity(5 + version.len() + bytes.len());
                out.push(2);
                out.extend_from_slice(&(version.len() as u32).to_le_bytes());
                out.extend_from_slice(version);
                out.extend_from_slice(bytes);
                return out;
            }
            Self::Presence(bytes) => (3, bytes),
            Self::Checkpoint(bytes) => (4, bytes),
            Self::Goodbye => return vec![5],
        };
        let mut out = Vec::with_capacity(1 + body.len());
        out.push(kind);
        out.extend_from_slice(body);
        out
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let (kind, body) = bytes.split_first()?;
        Some(match kind {
            0 => Self::Hello(body.to_vec()),
            1 => Self::Ack(body.to_vec()),
            2 => {
                let (len, rest) = body.split_first_chunk::<4>()?;
                let (version, bytes) = rest.split_at_checked(u32::from_le_bytes(*len) as usize)?;
                Self::Update { version: version.to_vec(), bytes: bytes.to_vec() }
            }
            3 => Self::Presence(body.to_vec()),
            4 => Self::Checkpoint(body.to_vec()),
            5 if body.is_empty() => Self::Goodbye,
            _ => return None,
        })
    }

    /// The frames that carry this message, each at most `budget` bytes.
    /// `None` when the message is over `most`.
    pub(super) fn frames(&self, from: u64, budget: usize, most: usize) -> Option<Vec<Vec<u8>>> {
        let message = self.encode();
        if message.len() > most {
            return None;
        }
        let id = hash(&message);
        let room = budget.max(LEAST_FRAME) - HEADER;
        let parts = message.len().div_ceil(room) as u32;
        let frame = |(part, chunk): (usize, &[u8])| {
            let mut out = Vec::with_capacity(HEADER + chunk.len());
            out.push(VERSION);
            out.extend_from_slice(&from.to_le_bytes());
            out.extend_from_slice(&id.to_le_bytes());
            out.extend_from_slice(&(part as u32).to_le_bytes());
            out.extend_from_slice(&parts.to_le_bytes());
            out.extend_from_slice(chunk);
            out
        };
        Some(message.chunks(room).enumerate().map(frame).collect())
    }
}

/// What a frame led to.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Taken {
    /// It was the last part missing: the message and its sender.
    Whole(u64, Message),
    /// More parts are to come.
    Part,
    /// It, or the message it completed, is damaged or past a limit.
    Damaged,
}

/// The parts of one unfinished message.
struct Set {
    parts: BTreeMap<u32, Vec<u8>>,
    of: u32,
    bytes: usize,
    /// When its last new part arrived.
    at: u64,
}

impl Set {
    fn cost(&self) -> usize {
        self.bytes + self.parts.len() * PART_COST
    }
}

/// Unfinished messages, by sender and ID.
#[derive(Default)]
pub(super) struct Parts {
    sets: BTreeMap<(u64, u64), Set>,
    held: usize,
}

impl Parts {
    /// Takes in a frame at time `now`.
    pub(super) fn take(&mut self, frame: &[u8], now: u64) -> Taken {
        let Some((from, id, part, of, chunk)) = read(frame) else { return Taken::Damaged };
        if of == 1 {
            return whole(from, id, chunk);
        }
        let key = (from, id);
        if self.sets.get(&key).is_some_and(|set| set.of != of) {
            self.drop_set(key);
        }
        if !self.sets.contains_key(&key) {
            self.make_room(from);
        }
        let set =
            self.sets.entry(key).or_insert(Set { parts: BTreeMap::new(), of, bytes: 0, at: now });
        if set.parts.contains_key(&part) {
            return Taken::Part;
        }
        set.bytes += chunk.len();
        set.at = now;
        set.parts.insert(part, chunk.to_vec());
        self.held += chunk.len() + PART_COST;
        if set.bytes > MOST_MESSAGE || self.held > MOST_HELD {
            self.drop_set(key);
            return Taken::Damaged;
        }
        if set.parts.len() < of as usize {
            return Taken::Part;
        }
        let Some(set) = self.drop_set(key) else { return Taken::Damaged };
        let mut message = Vec::with_capacity(set.bytes);
        for chunk in set.parts.values() {
            message.extend_from_slice(chunk);
        }
        whole(from, id, &message)
    }

    /// Drops the messages that have waited too long for a part. `true`
    /// when there were any.
    pub(super) fn expire(&mut self, now: u64) -> bool {
        let old: Vec<_> = (self.sets.iter())
            .filter(|(_, set)| now.saturating_sub(set.at) >= SET_LIFE)
            .map(|(key, _)| *key)
            .collect();
        for key in &old {
            self.drop_set(*key);
        }
        !old.is_empty()
    }

    /// When a part last arrived of a message still unfinished.
    pub(super) fn latest(&self) -> Option<u64> {
        self.sets.values().map(|set| set.at).max()
    }

    /// When the first unfinished message will have waited too long.
    pub(super) fn next_expiry(&self) -> Option<u64> {
        self.sets.values().map(|set| set.at.saturating_add(SET_LIFE)).min()
    }

    fn drop_set(&mut self, key: (u64, u64)) -> Option<Set> {
        let set = self.sets.remove(&key)?;
        self.held -= set.cost();
        Some(set)
    }

    /// Makes room for one more message of `from`: the one of its
    /// messages that has waited longest goes.
    fn make_room(&mut self, from: u64) {
        let of_sender = || self.sets.range((from, 0)..=(from, u64::MAX));
        if of_sender().count() < MOST_SETS {
            return;
        }
        if let Some(key) = of_sender().min_by_key(|(_, set)| set.at).map(|(key, _)| *key) {
            self.drop_set(key);
        }
    }
}

/// The one frame that carries `message`, whatever it says.
pub(super) fn frame_of(from: u64, message: &[u8]) -> Vec<u8> {
    let mut out = vec![VERSION];
    out.extend_from_slice(&from.to_le_bytes());
    out.extend_from_slice(&hash(message).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(message);
    out
}

fn whole(from: u64, id: u64, message: &[u8]) -> Taken {
    if message.len() > MOST_MESSAGE || hash(message) != id {
        return Taken::Damaged;
    }
    Message::decode(message).map_or(Taken::Damaged, |message| Taken::Whole(from, message))
}

/// The sending replica a frame names.
pub(super) fn sender(frame: &[u8]) -> Option<u64> {
    read(frame).map(|(from, ..)| from)
}

fn read(frame: &[u8]) -> Option<(u64, u64, u32, u32, &[u8])> {
    let (version, rest) = frame.split_first()?;
    let (from, rest) = rest.split_first_chunk::<8>()?;
    let (id, rest) = rest.split_first_chunk::<8>()?;
    let (part, rest) = rest.split_first_chunk::<4>()?;
    let (of, chunk) = rest.split_first_chunk::<4>()?;
    let (part, of) = (u32::from_le_bytes(*part), u32::from_le_bytes(*of));
    let fits = *version == VERSION && part < of && of as usize <= MOST_PARTS && !chunk.is_empty();
    fits.then_some((u64::from_le_bytes(*from), u64::from_le_bytes(*id), part, of, chunk))
}

fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn update(len: usize) -> Message {
        let bytes = (0..len).map(|i| (i * 31 % 251) as u8).collect();
        Message::Update { version: vec![1, 2, 3], bytes }
    }

    #[test]
    fn a_message_comes_back_from_its_frames_in_any_order_and_repeated() {
        for budget in [0, 1024, 1500, 256 << 10] {
            let message = update(10_000);
            let mut frames = message.frames(7, budget, MOST_MESSAGE).unwrap();
            assert!(frames.iter().all(|frame| frame.len() <= budget.max(LEAST_FRAME)));
            frames.reverse();
            let last = frames.pop().unwrap();
            let mut parts = Parts::default();
            for frame in frames.iter().chain(&frames) {
                assert_eq!(parts.take(frame, 0), Taken::Part);
            }
            assert_eq!(parts.take(&last, 0), Taken::Whole(7, message));
            assert_eq!((parts.held, parts.sets.len()), (0, 0));
        }
    }

    #[test]
    fn damage_is_found() {
        for message in [update(3000), Message::Hello(vec![1]), Message::Presence(vec![])] {
            let frames = message.frames(7, 1024, MOST_MESSAGE).unwrap();
            for at in 0..frames[0].len() {
                let mut parts = Parts::default();
                let mut bent = frames[0].clone();
                bent[at] ^= 1;
                let mut results = vec![parts.take(&bent, 0)];
                results.extend(frames[1..].iter().map(|frame| parts.take(frame, 0)));
                // The sender is the transport's to vouch for.
                let named_other = (1..9).contains(&at) && frames.len() == 1;
                assert!(
                    named_other || !results.iter().any(|r| matches!(r, Taken::Whole(..))),
                    "byte {at}"
                );
            }
        }
    }

    #[test]
    fn unfinished_messages_are_bounded_and_expire() {
        let mut parts = Parts::default();
        for len in 0..50 {
            let frames = update(5_000 + len).frames(7, 1024, MOST_MESSAGE).unwrap();
            assert_eq!(parts.take(&frames[0], len as u64), Taken::Part);
        }
        assert_eq!(parts.sets.len(), MOST_SETS);
        assert_eq!(parts.latest(), Some(49));
        assert!(!parts.expire(SET_LIFE + 45));
        assert!(parts.expire(SET_LIFE + 49));
        assert_eq!((parts.held, parts.sets.len()), (0, 0));
    }

    #[test]
    fn a_message_past_the_limit_is_not_sent() {
        assert!(update(MOST_MESSAGE).frames(7, 1024, MOST_MESSAGE).is_none());
        let most = update(MOST_MESSAGE - 8).frames(7, 1024, MOST_MESSAGE).unwrap();
        assert!(most.len() <= MOST_PARTS);
    }
}
