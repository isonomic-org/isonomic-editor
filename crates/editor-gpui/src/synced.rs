// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The shared documents of a page's synced blocks (B53), as its state
//! holds them: one state per shared document, however many blocks show
//! it, and one undo order over them and the page.

use std::collections::BTreeMap;

use editor_model::{BlockId, Document, Selection, Synced, kinds, synced};
use editor_store::{JointHistory, Store};
use ui::{App, AppContext as _, Context, Entity, Task};

use crate::events::EditorEvent;
use crate::host_types::SharedDoc;
use crate::state::EditorState;

/// A page's shared documents.
#[derive(Default)]
pub(crate) struct SharedDocs {
    by_id: BTreeMap<String, Shared>,
    /// The synced block the caret is in, good while the page has just
    /// that block selected.
    inside: Option<BlockId>,
}

enum Shared {
    /// The host was asked for it.
    Opening(#[allow(dead_code)] Task<()>),
    /// The host has none, or what it gave cannot be read.
    Missing,
    Open(Entity<EditorState>),
}

/// How far the shared document of a synced block is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SharedStatus {
    /// Not asked for: no synced block with it was drawn yet, or there is
    /// no host.
    Closed,
    Opening,
    Missing,
    Open,
}

/// Where a step was undone or done again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Stepped {
    Page,
    Shared(String),
}

/// What the caret meets on its way out of a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stop {
    Text(BlockId),
    Table(BlockId),
    Synced(BlockId),
}

impl EditorState {
    /// How far shared document `id` is.
    pub fn shared_status(&self, id: &str) -> SharedStatus {
        match self.shared.by_id.get(id) {
            None => SharedStatus::Closed,
            Some(Shared::Opening(_)) => SharedStatus::Opening,
            Some(Shared::Missing) => SharedStatus::Missing,
            Some(Shared::Open(_)) => SharedStatus::Open,
        }
    }

    /// The state of shared document `id`, once it is open.
    pub fn shared(&self, id: &str) -> Option<&Entity<EditorState>> {
        match self.shared.by_id.get(id)? {
            Shared::Open(state) => Some(state),
            _ => None,
        }
    }

    /// The open shared documents, by ID.
    pub fn open_shared(&self) -> impl Iterator<Item = (&str, &Entity<EditorState>)> {
        self.shared.by_id.iter().filter_map(|(id, shared)| match shared {
            Shared::Open(state) => Some((id.as_str(), state)),
            _ => None,
        })
    }

    /// The shared document synced block `block` shows, when its ID can
    /// be one.
    pub(crate) fn shared_of(&self, block: BlockId) -> Option<String> {
        let doc = self.snapshot();
        let id = Synced::of(doc.block_ref(block)?)?.shared;
        synced::is_shared_id(&id).then_some(id)
    }

    /// The synced block the caret is in: commands are then for its
    /// shared document, not for the page.
    pub fn inside_synced(&self) -> Option<BlockId> {
        let id = self.shared.inside?;
        (self.selection == Selection::Blocks(vec![id])).then_some(id)
    }

    /// The shared document the caret is in, if it is in one.
    pub fn inside_shared(&self) -> Option<&Entity<EditorState>> {
        self.shared(&self.shared_of(self.inside_synced()?)?)
    }

    /// Notes that the caret is in synced block `block`, which the page
    /// has selected meanwhile.
    pub(crate) fn enter_shared(&mut self, block: BlockId, cx: &mut Context<Self>) {
        self.select(Selection::Blocks(vec![block]), cx);
        if self.shared.inside.replace(block) != Some(block) {
            cx.notify();
        }
    }

    /// Notes that the caret is the page's own.
    pub(crate) fn leave_shared(&mut self, cx: &mut Context<Self>) {
        if self.shared.inside.take().is_some() {
            cx.notify();
        }
    }

    pub(crate) fn opening_shared(&mut self, id: String, task: Task<()>) {
        self.shared.by_id.insert(id, Shared::Opening(task));
    }

    /// Lets a shared document that was missing be asked for again.
    pub(crate) fn forget_missing(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.shared_status(id) == SharedStatus::Missing {
            self.shared.by_id.remove(id);
            cx.notify();
        }
    }

    /// Takes what came of asking for shared document `id`.
    pub(crate) fn opened_shared(
        &mut self,
        id: String,
        opened: Option<EditorState>,
        cx: &mut Context<Self>,
    ) {
        match opened {
            Some(state) => self.hold_shared(id, state, cx),
            None => {
                self.shared.by_id.insert(id, Shared::Missing);
                cx.notify();
            }
        }
    }

    /// Holds `state` as shared document `id`. Its undo steps are in one
    /// order with the page's.
    pub(crate) fn hold_shared(
        &mut self,
        id: String,
        mut state: EditorState,
        cx: &mut Context<Self>,
    ) {
        state.is_shared = true;
        state.commands = self.commands.clone();
        state.has_host = self.has_host;
        state.store.join_history(self.store.joint_history());
        let state = cx.new(|_| state);
        let named = id.clone();
        // It lives as long as the page, and so does what hears it.
        cx.subscribe(&state, move |_, _, event: &EditorEvent, cx| match event {
            EditorEvent::Edited => cx.emit(EditorEvent::SharedEdited(named.clone())),
            EditorEvent::Submitted | EditorEvent::Faulted(_) => cx.emit(event.clone()),
            _ => {}
        })
        .detach();
        self.shared.by_id.insert(id, Shared::Open(state));
        self.sync_shared(cx);
        cx.notify();
    }

    /// Makes the open shared documents the kind of editor the page is.
    pub(crate) fn sync_shared(&self, cx: &mut Context<Self>) {
        for (_, shared) in self.open_shared() {
            let same = {
                let shared = shared.read(cx);
                shared.preset == self.preset && shared.read_only == self.read_only && shared.grows
            };
            if !same {
                shared.update(cx, |shared, cx| {
                    shared.read_only = self.read_only;
                    shared.set_preset(self.preset, cx);
                    shared.set_grows(true, cx);
                });
            }
        }
    }

    /// The state of what the host gave for a shared document: an empty
    /// one when it gave no bytes. `None` when they cannot be read.
    pub(crate) fn read_shared(
        specs: editor_blocks::Specs,
        given: SharedDoc,
        cx: &mut App,
    ) -> Task<Option<EditorState>> {
        // A shared document holds no synced block (B53): to it, one is of
        // a type it does not know.
        let specs = specs.without(kinds::SYNCED);
        if given.bytes.is_empty() {
            return Task::ready(Some(Self::empty(specs, given.replica)));
        }
        let (known, replica) = (specs.clone(), given.replica);
        let reading =
            cx.background_spawn(async move { crate::open::read(&known, &given.bytes, replica) });
        cx.spawn(async move |_| Some(Self::over_with(reading.await.ok()?, specs)))
    }

    /// Whether blocks of `kind` can be put in this document.
    pub(crate) fn takes(&self, kind: &str) -> bool {
        self.preset.offers(kind) && !(self.is_shared && kind == kinds::SYNCED)
    }

    /// The first thing from block `from`, or from an end of the document
    /// without one, that a caret going `forward` can go into.
    pub(crate) fn next_stop(
        &self,
        doc: &Document,
        from: Option<BlockId>,
        forward: bool,
    ) -> Option<Stop> {
        let step = |at: BlockId| match forward {
            true => doc.next_in_order(at),
            false => doc.prev_in_order(at),
        };
        let mut at = match from {
            Some(from) => step(from),
            None if forward => doc.root().first().copied(),
            None => doc.flat().last().copied(),
        };
        while let Some(id) = at {
            let hidden = self.is_hidden(doc, id);
            if !hidden && doc.edits_text(id) {
                return Some(Stop::Text(id));
            }
            let kind = &doc.get(id)?.kind;
            if !hidden && kind.is(kinds::TABLE) && doc.registry().is_known(kind) {
                return Some(Stop::Table(id));
            }
            if !hidden && kind.is(kinds::SYNCED) && doc.registry().is_known(kind) {
                return Some(Stop::Synced(id));
            }
            at = step(id);
        }
        None
    }
}

impl EditorState {
    /// Undoes the last step, which may be in a shared document.
    pub fn undo(&mut self, cx: &mut Context<Self>) {
        self.step(false, cx);
    }

    /// Does the step undone last again, which may be in a shared
    /// document.
    pub fn redo(&mut self, cx: &mut Context<Self>) {
        self.step(true, cx);
    }

    /// Whether there is a step to undo, in the page or a shared document
    /// of its.
    pub fn can_undo_any(&self, cx: &App) -> bool {
        self.next_step(false, cx).is_some()
    }

    /// As [`EditorState::can_undo_any`], to redo.
    pub fn can_redo_any(&self, cx: &App) -> bool {
        self.next_step(true, cx).is_some()
    }

    fn next_step(&self, redo: bool, cx: &App) -> Option<Stepped> {
        let shared: Vec<(&str, &Store)> =
            self.open_shared().map(|(id, state)| (id, &state.read(cx).store)).collect();
        let stores = std::iter::once(&self.store).chain(shared.iter().map(|(_, store)| *store));
        let at = match redo {
            true => JointHistory::next_redo(stores),
            false => JointHistory::next_undo(stores),
        }?;
        Some(match at.checked_sub(1).and_then(|at| shared.get(at)) {
            Some((id, _)) => Stepped::Shared((*id).to_owned()),
            None => Stepped::Page,
        })
    }

    /// Undoes or redoes the next step and says where it was.
    pub(crate) fn step(&mut self, redo: bool, cx: &mut Context<Self>) -> Option<Stepped> {
        if self.is_read_only() {
            return None;
        }
        let step = self.next_step(redo, cx)?;
        match &step {
            Stepped::Page => {
                self.shared.inside = None;
                self.step_here(redo, cx);
            }
            Stepped::Shared(id) => {
                let shared = self.shared(id)?.clone();
                shared.update(cx, |shared, cx| shared.step_here(redo, cx));
            }
        }
        Some(step)
    }

    fn step_here(&mut self, redo: bool, cx: &mut Context<Self>) {
        let done = if redo { self.store.redo() } else { self.store.undo() };
        let Some(done) = done else { return };
        self.reshaped(&done.changes);
        self.selection = done.selection.unwrap_or_else(|| self.selection.clone());
        self.settle();
        self.edited(cx);
    }
}
