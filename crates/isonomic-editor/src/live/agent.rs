// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use editor_model::{BlockId, Document, InlineText, ModelError, Position, Selection};
use editor_store::{AgentSession, Presence, StoreError};
use ui::{App, AppContext as _, Context, Entity, EventEmitter};

use super::{Link, Side, Transport, Voice};
use crate::{Editor, Error};

/// Someone who edits without a view: an assistant, or a program.
///
/// It has a replica of its own, so its edits are told apart from the
/// person's, and neither undoes the other's. Nothing it does shows in
/// an editor until both have joined a channel ([`Agent::link`]).
///
/// A handle: clones are the same agent.
#[derive(Clone)]
pub struct Agent {
    held: Entity<Held>,
}

pub(super) struct Held {
    pub(super) session: AgentSession,
    pub(super) voice: Voice,
}

/// The agent edited, or its caret moved.
pub(super) struct Edited;

impl EventEmitter<Edited> for Held {}

impl Held {
    pub(super) fn presence(&self, name: &str, seq: u64) -> Vec<u8> {
        let caret =
            self.session.stream_position().map(|at| Selection::Text { anchor: at, head: at });
        Presence::encode(self.session.store(), name, seq, caret.as_ref())
    }
}

impl Editor {
    /// An agent named `name` that starts from this editor's document.
    /// `replica` follows the rule of [`crate::Options::replica`].
    pub fn agent(&self, name: &str, replica: u64, cx: &mut App) -> Result<Agent, Error> {
        let mut session = self
            .read(cx, |state| AgentSession::start(name, state.store(), replica))
            .map_err(|error| Error::Open(error.to_string()))?;
        session.store_mut().set_normalizer(editor_blocks::normalizer());
        let held = cx.new(|_| Held { session, voice: Voice::default() });
        Ok(Agent { held })
    }
}

impl Agent {
    /// Joins a channel, as [`Editor::link`] does, under the agent's
    /// name. The others see its caret while it writes.
    pub fn link(&self, transport: impl Transport, cx: &mut App) -> Link {
        let name = self.name(cx);
        Link::join(Side::Agent(self.held.clone()), Box::new(transport), &name, cx)
    }

    pub fn name(&self, cx: &App) -> String {
        self.held.read(cx).session.name().to_owned()
    }

    /// The document as the agent has it now.
    pub fn document(&self, cx: &App) -> Document {
        self.held.read(cx).session.read()
    }

    pub fn markdown(&self, cx: &App) -> String {
        editor_formats::to_markdown(&self.document(cx))
    }

    /// Puts in a block of type `kind` (one of `model::kinds`, or an
    /// app's own) holding `text`, after the block `after` and beside
    /// it, or first in the document. One undo step of the agent's.
    pub fn insert_after(
        &self,
        after: Option<BlockId>,
        kind: &str,
        text: &str,
        cx: &mut App,
    ) -> Result<BlockId, Error> {
        self.edit(cx, |session| {
            let doc = session.read();
            let (parent, index) = match after {
                None => (None, 0),
                Some(id) if doc.get(id).is_some() => {
                    (doc.parent(id), doc.index_in_parent(id).unwrap_or(0) + 1)
                }
                Some(id) => return Err(ModelError::UnknownBlock(id).into()),
            };
            session.insert_block(parent, index, kind, InlineText::plain(text))
        })
    }

    /// Starts writing at `at`. What [`Agent::write`] adds from here on
    /// is one undo step, until [`Agent::finish`] or another edit of the
    /// agent's; the place follows other people's edits.
    pub fn begin(&self, at: Position, cx: &mut App) -> Result<(), Error> {
        self.edit(cx, |session| session.begin_stream(at))
    }

    /// Writes the next piece of text. Fails when nothing was begun, or
    /// the block is gone.
    pub fn write(&self, piece: &str, cx: &mut App) -> Result<(), Error> {
        self.edit(cx, |session| session.stream(piece).map(|_| ()))
    }

    /// Ends the writing. `false` when none was begun.
    pub fn finish(&self, cx: &mut App) -> bool {
        self.held.update(cx, |held, cx| {
            cx.emit(Edited);
            held.session.end_stream()
        })
    }

    /// Takes back the agent's last step, and nobody else's. `false`
    /// when there is none.
    pub fn undo(&self, cx: &mut App) -> bool {
        self.held.update(cx, |held, cx| {
            cx.emit(Edited);
            held.session.undo().is_some()
        })
    }

    fn edit<R>(
        &self,
        cx: &mut App,
        edit: impl FnOnce(&mut AgentSession) -> Result<R, StoreError>,
    ) -> Result<R, Error> {
        self.held.update(cx, |held, cx: &mut Context<Held>| {
            cx.emit(Edited);
            edit(&mut held.session).map_err(|error| Error::Edit(error.to_string()))
        })
    }
}
