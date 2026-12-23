// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Making and taking apart synced blocks in the editor (B53), keeping
//! the page's copies fresh, and what a copy or an export takes of them.

use std::collections::HashMap;

use editor_commands::{self as cmd, Edit};
use editor_model::{
    BlockId, Document, Intent, Op, PropValue, Selection, Synced, Transaction, kinds,
};
use ui::{App, ClipboardItem, Context, SharedString};

use crate::block_menu::BlockAction;
use crate::clipboard::Copied;
use crate::events::EditorEvent;
use crate::host_types::NewShared;
use crate::state::EditorState;
use crate::synced::SharedStatus;
use crate::view::EditorView;

impl EditorState {
    /// Whether the blocks of `selection` can be moved into a shared
    /// document: the host keeps them, and none is or holds a synced
    /// block.
    fn shares(&self, doc: &Document, selection: &Selection) -> bool {
        self.keeps_shared
            && !self.is_read_only()
            && self.takes(kinds::SYNCED)
            && doc.registry().is_known(&editor_model::BlockKind::new(kinds::SYNCED))
            && cmd::blocks_to_share(doc, selection).is_some()
    }

    /// The rows a block's menu has for synced blocks.
    pub(crate) fn synced_rows(
        &self,
        doc: &Document,
        block: BlockId,
    ) -> Vec<(SharedString, BlockAction)> {
        let row = |title, action| (SharedString::new_static(title), action);
        if doc.block_ref(block).and_then(Synced::of).is_some() {
            return vec![
                row("Copy synced block", BlockAction::CopySynced),
                row("Unsync", BlockAction::Unsync),
            ];
        }
        match self.shares(doc, &Selection::Blocks(vec![block])) {
            true => vec![row("Turn into synced block", BlockAction::Share)],
            false => Vec::new(),
        }
    }

    /// Moves the blocks the selection touches into a new shared document
    /// and puts a synced block in their place, once the host has made
    /// room for it. `false`, asking nothing, when they cannot be.
    pub fn turn_into_synced(&mut self, cx: &mut Context<Self>) -> bool {
        let doc = self.snapshot();
        if !self.shares(&doc, &self.selection) {
            return false;
        }
        cx.emit(EditorEvent::Share { selection: self.selection.clone() });
        true
    }

    /// Moves the blocks of `selection` into `made`, which the host made.
    /// `false`, with nothing changed, when they are gone by now or its ID
    /// is one in use.
    pub(crate) fn share_into(
        &mut self,
        selection: &Selection,
        made: NewShared,
        cx: &mut Context<Self>,
    ) -> bool {
        // The page's tables are copied whole.
        let doc = self.document();
        if !self.shares(&doc, selection) || self.shared_status(&made.id) == SharedStatus::Open {
            return false;
        }
        let Some(content) = cmd::blocks_to_share(&doc, selection) else { return false };
        let placed = Synced::new(made.id.as_str(), editor_formats::synced_fallback(&content));
        let Some(tx) = cmd::turn_into_synced(&doc, selection, &placed, self.store.ids()) else {
            return false;
        };
        let specs = self.specs.without(kinds::SYNCED);
        let Some(shared) = Self::holding(specs, &content, made.replica) else { return false };
        if !self.run(Some(tx), cx) {
            return false;
        }
        self.hold_shared(made.id.clone(), shared, cx);
        self.announce("Turned into synced block");
        // For the app to save it.
        cx.emit(EditorEvent::SharedEdited(made.id));
        true
    }

    /// A new document of `content`'s blocks, all of them or none.
    fn holding(specs: editor_blocks::Specs, content: &Document, replica: u64) -> Option<Self> {
        let mut store = editor_store::Store::new(specs.registry(), replica);
        store.set_normalizer(editor_blocks::normalizer());
        let ops = content.insert_ops();
        let tx = Transaction { ops, selection: None, intent: Intent::Command };
        store.apply_unrecorded(&tx).ok()?;
        // Read back, so that it makes no ID the blocks brought with them.
        let bytes = store.export_snapshot().ok()?;
        Some(Self::over_with(crate::open::read(&specs, &bytes, replica).ok()?, specs))
    }

    /// Puts another synced block showing shared document `id` in at the
    /// selection. `false`, with nothing changed, when it is refused, or
    /// the editor is read-only or compact.
    pub fn insert_synced(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let doc = self.snapshot();
        let live = self.live_shared(cx).remove(id);
        let kept = live.map(|live| editor_formats::synced_fallback(&live)).unwrap_or_default();
        let placed = Synced::new(id, kept);
        let tx = cmd::insert_synced(&doc, &self.selection, &placed, self.store.ids());
        self.run(tx.filter(|tx| self.offers_tx(tx)), cx)
    }

    /// Puts copies of what synced block `block` shows in its place, as
    /// the page's own blocks: the shared document as it is, or the copy
    /// the page keeps when that is not open. `false`, with nothing
    /// changed, when there is neither.
    pub fn unsync(&mut self, block: BlockId, cx: &mut Context<Self>) -> bool {
        let doc = self.snapshot();
        let live = self.shared_of(block).and_then(|id| self.live_shared(cx).remove(&id));
        let Some(content) = live.or_else(|| editor_formats::read_fallback(&doc, block)) else {
            return false;
        };
        let tx = cmd::unsync(&doc, block, &content, self.store.ids());
        let done = self.run(tx, cx);
        if done {
            self.announce("Unsynced");
        }
        done
    }

    /// The open shared documents as they are now, by ID.
    pub fn live_shared(&self, cx: &App) -> HashMap<String, Document> {
        self.open_shared().map(|(id, state)| (id.to_owned(), state.read(cx).document())).collect()
    }

    /// Writes into each synced block a copy of what its shared document
    /// says now, where that is open and the copy is another, with no
    /// undo step. For an app to call before it saves the page. `true`
    /// when any was written.
    pub fn refresh_fallbacks(&mut self, cx: &mut Context<Self>) -> bool {
        let live = self.live_shared(cx);
        if live.is_empty() {
            return false;
        }
        let mut wrote = false;
        for (block, kept) in stale(&self.snapshot(), &live) {
            let edit = Edit::new().set_prop(block, editor_model::synced::FALLBACK, kept);
            wrote |= self.settle_edit(block, |_| Some(edit), cx);
        }
        wrote
    }

    /// The selection as [`EditorState::copy_with_payload`] gives it, with
    /// what its synced blocks show now.
    pub fn copy_live(&self, cx: &App) -> Option<Copied> {
        self.copied(&self.live_shared(cx))
    }
}

/// The synced blocks of `doc` whose copy is not what `live` holds, with
/// the copy they should keep.
pub(crate) fn stale(doc: &Document, live: &HashMap<String, Document>) -> Vec<(BlockId, String)> {
    let blocks = doc.flat().into_iter().filter_map(|id| {
        let synced = Synced::of(doc.block_ref(id)?)?;
        let kept = editor_formats::synced_fallback(live.get(&synced.shared)?);
        (kept != synced.fallback).then_some((id, kept))
    });
    blocks.collect()
}

/// `fragment` with the copies its synced blocks keep made current.
pub(crate) fn freshened(mut fragment: Document, live: &HashMap<String, Document>) -> Document {
    if !live.is_empty() {
        for (id, kept) in stale(&fragment, live) {
            let key = editor_model::synced::FALLBACK.to_owned();
            // One that a limit refuses keeps the copy it had.
            let _ = fragment.apply(&Op::SetProp { id, key, value: Some(PropValue::Text(kept)) });
        }
    }
    fragment
}

impl EditorView {
    /// Asks the host for a new shared document, and moves the blocks of
    /// `selection` into it when it comes.
    pub(crate) fn share(&mut self, selection: Selection, cx: &mut Context<Self>) {
        let Some(host) = self.custom.host.clone() else { return };
        let made = host.shared_create(cx);
        // One at a time: asking again drops the ask before it.
        self.synced.making = Some(cx.spawn(async move |this, cx| {
            let made = made.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(made) = made {
                    this.state.update(cx, |state, cx| state.share_into(&selection, made, cx));
                }
            });
        }));
    }

    /// Puts synced block `block` on the clipboard: pasted, it shows the
    /// same shared document.
    pub(crate) fn copy_synced(&mut self, block: BlockId, cx: &mut Context<Self>) {
        let copied = self.state.update(cx, |state, cx| {
            state.select(Selection::Blocks(vec![block]), cx);
            state.copy_live(cx)
        });
        if let Some(copied) = copied {
            cx.write_to_clipboard(ClipboardItem::from(copied));
        }
    }
}
