// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Other people's carets and selections.
//!
//! Presence travels beside the document: the app sends
//! [`Editor::presence_update`] to the other replicas with its own
//! events, each replica takes it in with [`Editor::receive_presence`],
//! and the editor draws each peer's selection and caret in a color of
//! its own. None of it is ever written to the document or its history.
//! Times are the app's own clock, in milliseconds.

use editor_model::Selection;
use ui::App;

use crate::Editor;

/// Another replica's person, as this editor last heard.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Peer {
    pub replica: u64,
    pub name: String,
    /// Where the peer's selection is now in this document; `None` when
    /// it has none or its text is gone here.
    pub selection: Option<Selection>,
}

impl Editor {
    /// The bytes that tell the other replicas where this editor's
    /// selection is, under the name `name`. `seq` must grow with each
    /// update sent, so that a late one is not taken for a newer one.
    pub fn presence_update(&self, name: &str, seq: u64, cx: &App) -> Vec<u8> {
        self.read(cx, |state| state.presence_update(name, seq))
    }

    /// Takes in another replica's presence at time `now`. `false` when
    /// the bytes are damaged, older than the last from that replica, or
    /// this replica's own; nothing changes then.
    pub fn receive_presence(&self, bytes: &[u8], now: u64, cx: &mut App) -> bool {
        let state = self.state(cx);
        state.update(cx, |state, cx| state.receive_presence(bytes, now, cx))
    }

    /// Forgets the peers not heard from in the `timeout` milliseconds
    /// before `now`, and returns their replicas.
    pub fn expire_presence(&self, now: u64, timeout: u64, cx: &mut App) -> Vec<u64> {
        let state = self.state(cx);
        state.update(cx, |state, cx| state.expire_presence(now, timeout, cx))
    }

    /// Forgets a peer that left. `false` when it was not known.
    pub fn remove_peer(&self, replica: u64, cx: &mut App) -> bool {
        let state = self.state(cx);
        state.update(cx, |state, cx| state.remove_peer(replica, cx))
    }

    /// The peers this editor knows, by replica.
    pub fn peers(&self, cx: &App) -> Vec<Peer> {
        self.read(cx, |state| {
            (state.peers().into_iter())
                .map(|peer| Peer {
                    replica: peer.replica,
                    name: peer.name,
                    selection: peer.selection,
                })
                .collect()
        })
    }
}
