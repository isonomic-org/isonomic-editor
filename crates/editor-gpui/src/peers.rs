// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Other people's carets and selections, drawn over the document and
//! never written to it. The state keeps what other replicas last said
//! about where their person is ([`editor_store::Presence`]); the view
//! draws each peer's selection in a color of its own and its caret as a
//! thin bar.

use std::collections::HashMap;
use std::ops::Range;

use editor_model::{Document, Selection};
use editor_store::{Peer, Presence};
use ui::component::ActiveTheme as _;
use ui::{App, Context, Hsla};

use crate::colors::{TEXT_COLORS, text_color};
use crate::state::EditorState;
use crate::view::EditorView;

/// Tinted ranges by leaf key.
type Tints = HashMap<u64, Vec<(Range<usize>, Hsla)>>;

/// Carets by leaf key, offset and color.
type Bars = Vec<(u64, usize, Hsla)>;

/// How strongly a peer's selection tints the text under it.
const PEER_TINT: f32 = 0.25;

impl EditorState {
    /// The bytes that tell other replicas where this replica's person
    /// is now, named `name`. `seq` must grow with each one sent.
    pub fn presence_update(&self, name: &str, seq: u64) -> Vec<u8> {
        Presence::encode(&self.store, name, seq, Some(&self.selection))
    }

    /// Takes in another replica's presence at time `now`, in the
    /// caller's milliseconds. `false` when the bytes are damaged, stale
    /// or this replica's own.
    pub fn receive_presence(&mut self, bytes: &[u8], now: u64, cx: &mut Context<Self>) -> bool {
        let taken = self.presence.receive(&self.store, bytes, now);
        if taken {
            cx.notify();
        }
        taken
    }

    /// Forgets the peers not heard from in `timeout` milliseconds
    /// before `now`, and returns their replicas.
    pub fn expire_presence(&mut self, now: u64, timeout: u64, cx: &mut Context<Self>) -> Vec<u64> {
        let gone = self.presence.expire(now, timeout);
        if !gone.is_empty() {
            cx.notify();
        }
        gone
    }

    /// Forgets a peer that left.
    pub fn remove_peer(&mut self, replica: u64, cx: &mut Context<Self>) -> bool {
        let removed = self.presence.remove(replica);
        if removed {
            cx.notify();
        }
        removed
    }

    /// The peers, with their selections where they are now.
    pub fn peers(&self) -> Vec<Peer> {
        self.presence.peers(&self.store)
    }
}

/// The color a peer is drawn in: one of the text colors, the same for
/// a replica on every frame.
pub(crate) fn peer_color(replica: u64, cx: &App) -> Hsla {
    let name = TEXT_COLORS[(replica % TEXT_COLORS.len() as u64) as usize];
    text_color(name, cx).unwrap_or(cx.theme().caret)
}

impl EditorView {
    /// Every peer's selection as tinted ranges by leaf key, and its
    /// caret as a leaf key, an offset and a color.
    pub(crate) fn peer_marks(
        &self,
        doc: &Document,
        peers: &[Peer],
        cx: &App,
    ) -> (Tints, Bars) {
        let mut ranges: Tints = HashMap::new();
        let mut carets = Vec::new();
        for peer in peers {
            let Some(selection) = &peer.selection else { continue };
            let color = peer_color(peer.replica, cx);
            for (key, found) in self.decorations(doc, selection, color.opacity(PEER_TINT)) {
                ranges.entry(key).or_default().extend(found);
            }
            if let Selection::Text { head, .. } = selection {
                carets.push((self.keys.borrow_mut().of(head.block), head.offset, color));
            }
        }
        (ranges, carets)
    }
}
