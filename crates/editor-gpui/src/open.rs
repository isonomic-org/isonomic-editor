// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Saving a document as bytes and opening it again.
//!
//! Reading a long document back takes many frames' worth of time, so
//! a host that is already drawing opens with [`EditorState::load`],
//! which reads on another thread and hands the state over when it is
//! whole. To show something meanwhile, the host also saves the top of
//! the document with [`EditorState::save_top`], shows it at once with
//! [`EditorState::preview`], and swaps the whole state in with
//! [`EditorView::set_state`] when it is read.

use editor_blocks::{Specs, normalizer};
use editor_formats::FormatError;
use editor_model::{Intent, Limits, Selection, Transaction};
use editor_store::{Store, StoreError};
use ui::{App, AppContext as _, Context, Entity, Subscription, Task};

use crate::state::EditorEvent;
use crate::{EditorState, EditorView};

impl EditorState {
    /// The document and its history as bytes, for [`EditorState::open`]
    /// and [`EditorState::load`] to read back.
    pub fn save(&self) -> Result<Vec<u8>, StoreError> {
        self.store.export_snapshot()
    }

    /// Opens a saved document on the calling thread. `replica` must be
    /// unique among the replicas that will ever edit it.
    pub fn open(bytes: &[u8], replica: u64) -> Result<Self, StoreError> {
        Self::open_with(Specs::standard(), bytes, replica)
    }

    /// Opens a saved document of the types `specs` holds.
    pub fn open_with(specs: Specs, bytes: &[u8], replica: u64) -> Result<Self, StoreError> {
        Ok(Self::over_with(read(&specs, bytes, replica)?, specs))
    }

    /// Opens a saved document without holding up the thread that draws:
    /// the bytes are read in the background, and the state is made once
    /// they are.
    pub fn load(
        bytes: Vec<u8>,
        replica: u64,
        cx: &mut App,
    ) -> Task<Result<Entity<Self>, StoreError>> {
        Self::load_with(Specs::standard(), bytes, replica, cx)
    }

    /// As [`EditorState::load`], for a document of the types `specs`
    /// holds.
    pub fn load_with(
        specs: Specs,
        bytes: Vec<u8>,
        replica: u64,
        cx: &mut App,
    ) -> Task<Result<Entity<Self>, StoreError>> {
        let given = specs.clone();
        let reading = cx.background_spawn(async move { read(&given, &bytes, replica) });
        cx.spawn(async move |cx| {
            let store = reading.await?;
            Ok(cx.new(|_| Self::over_with(store, specs)))
        })
    }
}

impl EditorState {
    /// The first `blocks` top-level blocks and what is under them, as
    /// the canonical JSON, for [`EditorState::preview`]. A host saves it
    /// beside the document; a screenful is a few dozen blocks.
    pub fn save_top(&self, blocks: usize) -> String {
        editor_formats::to_json_head(&self.document(), blocks).to_string()
    }

    /// A state that shows the blocks a saved top holds and changes
    /// nothing: the selection moves, and edits, undo and redo are
    /// refused. Blocks keep their IDs, so a selection carries over to
    /// the whole document.
    pub fn preview(top: &str, replica: u64) -> Result<Self, FormatError> {
        Self::preview_with(Specs::standard(), top, replica)
    }

    /// As [`EditorState::preview`], for a document of the types `specs`
    /// holds.
    pub fn preview_with(specs: Specs, top: &str, replica: u64) -> Result<Self, FormatError> {
        let registry = specs.registry();
        let doc = editor_formats::from_json(top, registry.clone(), Limits::default())?;
        let mut store = Store::new(registry, replica);
        store.set_normalizer(normalizer());
        let tx = Transaction { ops: doc.insert_ops(), selection: None, intent: Intent::Command };
        store.apply_unrecorded(&tx).map_err(|error| FormatError::Syntax(error.to_string()))?;
        let mut state = Self::over_with(store, specs);
        state.read_only = true;
        Ok(state)
    }

    /// Whether this is a preview, or has the read-only preset: either
    /// way nothing changes it.
    pub fn is_read_only(&self) -> bool {
        self.read_only || self.preset == crate::preset::Preset::ReadOnly
    }
}

impl EditorView {
    /// Shows another state in this view, such as the whole document in
    /// place of its preview. The selection carries over where its
    /// blocks are in the new document.
    pub fn set_state(&mut self, state: Entity<EditorState>, cx: &mut Context<Self>) {
        let (selection, has_host, keeps_shared) = {
            let old = self.state.read(cx);
            (old.selection().clone(), old.has_host, old.keeps_shared)
        };
        // Uploads were for the blocks of the old document.
        let dropped = self.custom.media.borrow_mut().clear();
        drop(dropped);
        state.update(cx, |state, cx| {
            (state.has_host, state.keeps_shared) = (has_host, keeps_shared);
            let doc = state.snapshot();
            let fits = match &selection {
                Selection::Text { anchor, head } => {
                    [anchor, head].iter().all(|at| doc.get(at.block).is_some())
                }
                Selection::Blocks(ids) => ids.iter().all(|id| doc.get(*id).is_some()),
                Selection::Cells { table, .. } | Selection::CellText { table, .. } => {
                    doc.get(*table).is_some()
                }
                _ => false,
            };
            if fits {
                state.select(selection, cx);
            }
        });
        self._observe = Self::watch(&state, cx);
        self.state = state;
        self.projection.take();
        self.drop_synced();
        self.upstream = None;
        self.linking = None;
        cx.notify();
    }

    /// Redraws on every change of `state`.
    pub(crate) fn watch(state: &Entity<EditorState>, cx: &mut Context<Self>) -> Subscription {
        let events = cx.subscribe(state, |this, _, event: &EditorEvent, cx| this.heard(event, cx));
        let observe = cx.observe(state, |this, state, cx| {
            if this.upstream.as_ref() != Some(state.read(cx).selection()) {
                this.upstream = None;
            }
            this.drop_closed_search(cx);
            this.prune_synced(cx);
            state.update(cx, |state, cx| state.sync_shared(cx));
            // Any change shows the caret and starts its blink over.
            this.restart_blink(cx);
            cx.notify();
        });
        Subscription::join(observe, events)
    }
}

pub(crate) fn read(specs: &Specs, bytes: &[u8], replica: u64) -> Result<Store, StoreError> {
    let mut store = Store::open(specs.registry(), replica, bytes)?;
    // No table cell is read here (B36): the view reads the rows it
    // draws as it draws them, and the rest a slice at a time.
    store.set_normalizer(normalizer());
    Ok(store)
}
