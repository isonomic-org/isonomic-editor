// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The replicated document.
//!
//! A [`Store`] owns one replicated document per page and keeps an
//! [`editor_model::Document`] snapshot beside it. All change goes
//! through [`Store::apply`]; undo is local-only; `export` and `import`
//! move bytes that any transport can carry.
//!
//! This is the only crate that names the replication library.

// Named only to hold their versions (see Cargo.toml).
use loro_common as _;
use loro_delta as _;
use loro_internal as _;
use loro_kv_store as _;

mod agent;
mod anchor;
mod anchor_bytes;
mod cell_anchor;
mod comments;
mod convert;
mod error;
mod feed;
mod presence;
mod read;
mod store;
mod suggestions;
mod sync;
mod tables;
mod write;

pub use agent::AgentSession;
pub use anchor::Anchor;
pub use cell_anchor::CellPosition;
pub use comments::{
    Comments, MOST_AUTHOR_BYTES, MOST_COMMENT_BYTES, MOST_MESSAGES, Message, Target, Thread,
    ThreadId,
};
pub use editor_model::Normalizer;
pub use error::StoreError;
pub use feed::{ChangeEvent, DEFAULT_CAPACITY, Feed, FeedItem, Origin};
pub use presence::{Peer, Presence};
pub use store::{Checkpoint, JointHistory, Store, Undone, diff};
pub use suggestions::{
    MOST_SUGGESTED_EDITS, Status, Suggested, Suggestion, SuggestionId, Suggestions,
};
#[doc(hidden)]
pub use sync::raw_frame;
pub use sync::{DEFAULT_FRAME_BUDGET, Incoming, SyncSession, SyncState};
#[doc(hidden)]
pub use tables::lazy::cells_read;
