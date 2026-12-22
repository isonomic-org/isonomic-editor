// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Live editing: several people and agents in one document at once.
//!
//! An app gives the editor a [`Transport`], which carries bytes to
//! every other member of a channel, and gives the [`Link`] it gets back
//! the bytes that arrive. The link does the rest: it sends edits as
//! they are made, merges those of others, sends again what was lost,
//! catches up after a break, and shows everyone's caret. The bytes may
//! be lost, repeated or arrive in any order.
//!
//! An [`Agent`] edits through a replica of its own, so its edits are
//! told apart from the person's and undone apart, and joins a channel
//! as an editor does. A [`LocalChannel`] joins editors in one process.

mod agent;
mod local;

use std::time::{Duration, Instant};

use editor_gpui::EditorState;
use editor_store::{Incoming, Store, SyncSession, SyncState};
use ui::{App, AppContext as _, Context, Entity, EventEmitter, Subscription, Task};

pub use self::agent::Agent;
pub use self::local::LocalChannel;
use crate::change::Change;
use crate::{Editor, Error};

/// The least time between two flushes, in milliseconds: a drawn frame.
const FRAME: u64 = 16;
/// How often a caret that does not move is told again.
const PRESENCE_BEAT: u64 = 10_000;
/// A caret not heard of for this long goes.
const PRESENCE_LOST: u64 = 25_000;
/// The wait after an export that failed.
const RETRY: u64 = 1_000;

/// Carries bytes to every other member of a channel.
///
/// Losing, repeating and reordering them does no harm. Whether a
/// member may write is for the transport to check: a link believes what
/// it receives.
pub trait Transport: 'static {
    /// Sends one frame to all the others. Called on the main thread,
    /// so it hands the bytes on and returns.
    fn send(&self, frame: Vec<u8>);

    /// The most bytes one frame may have; at least 1 KiB is used.
    fn frame_budget(&self) -> usize {
        editor_store::DEFAULT_FRAME_BUDGET
    }
}

/// How a link stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LinkState {
    /// Waiting for the first answer. With nobody there it is
    /// [`LinkState::Live`] after about a second.
    Connecting,
    /// In step, as far as is known.
    Live,
    /// Edits known to exist have not arrived, or some made here have
    /// not been confirmed in time. The link keeps trying.
    Behind,
    /// [`Link::close`] was called: nothing is sent or taken in.
    Closed,
}

/// An editor's or an agent's place on a channel.
///
/// A handle: clones are the same link, which leaves the channel when
/// the last is dropped or [`Link::close`] is called.
#[derive(Clone)]
pub struct Link {
    inner: Entity<Inner>,
}

impl Link {
    /// Takes in a frame another member sent. Damaged frames are passed
    /// over.
    pub fn receive(&self, frame: &[u8], cx: &mut App) {
        self.inner.update(cx, |inner, cx| inner.receive(frame, cx));
    }

    pub fn state(&self, cx: &App) -> LinkState {
        self.inner.read(cx).told
    }

    /// Leaves the channel: the others stop showing this caret, and
    /// nothing more is sent or taken in. To come back, make a new link.
    pub fn close(&self, cx: &mut App) {
        self.inner.update(cx, |inner, cx| {
            inner.leave(cx);
            inner.tell(cx);
        });
    }

    /// Calls `on_change` each time the state changes, until the
    /// returned subscription is dropped.
    pub fn subscribe(
        &self,
        cx: &mut App,
        mut on_change: impl FnMut(LinkState, &mut App) + 'static,
    ) -> Subscription {
        cx.subscribe(&self.inner, move |_, state: &LinkState, cx| on_change(*state, cx))
    }
}

impl Editor {
    /// Joins a channel, showing the others `name` at this editor's
    /// caret. Every member needs a replica number of its own, and all
    /// must hold the same document: start one from another's saved
    /// bytes, or empty with [`Editor::new`], which then fills.
    ///
    /// The link sends and receives presence itself: do not call
    /// [`Editor::presence_update`] for this editor beside it.
    pub fn link(&self, transport: impl Transport, name: &str, cx: &mut App) -> Link {
        Link::join(Side::Editor(self.clone()), Box::new(transport), name, cx)
    }
}

/// Whose document a link keeps in step.
enum Side {
    Editor(Editor),
    Agent(Entity<agent::Held>),
}

impl Side {
    fn read<R>(&self, cx: &App, read: impl FnOnce(&Store) -> R) -> R {
        match self {
            Side::Editor(editor) => editor.read(cx, |state| read(state.store())),
            Side::Agent(held) => read(held.read(cx).session.store()),
        }
    }

    fn merge(&self, updates: &[u8], cx: &mut App) -> Result<(), Error> {
        match self {
            Side::Editor(editor) => editor.apply_update(updates, cx),
            Side::Agent(held) => held.update(cx, |held, _| {
                let merged = held.session.store_mut().import(updates);
                merged.map(|_| ()).map_err(|error| Error::Update(error.to_string()))
            }),
        }
    }

    fn presence(&self, name: &str, cx: &mut App) -> Vec<u8> {
        let seq = self.voice(cx, |voice| {
            voice.seq += 1;
            voice.seq
        });
        match self {
            Side::Editor(editor) => editor.presence_update(name, seq, cx),
            Side::Agent(held) => held.read(cx).presence(name, seq),
        }
    }

    /// Presence that shows no caret, for leaving.
    fn farewell(&self, name: &str, cx: &mut App) -> Vec<u8> {
        let seq = self.voice(cx, |voice| {
            voice.seq += 1;
            voice.seq
        });
        self.read(cx, |store| editor_store::Presence::encode(store, name, seq, None))
    }

    /// Does `peers` to the editor's record of the others' carets.
    fn peers(&self, cx: &mut App, peers: impl FnOnce(&mut EditorState, &mut Context<EditorState>)) {
        if let Side::Editor(editor) = self {
            editor.state(cx).update(cx, peers);
        }
    }

    fn voice<R>(&self, cx: &mut App, with: impl FnOnce(&mut Voice) -> R) -> R {
        match self {
            Side::Editor(editor) => editor.inner.update(cx, |inner, _| with(&mut inner.voice)),
            Side::Agent(held) => held.update(cx, |held, _| with(&mut held.voice)),
        }
    }
}

/// What outlives a link, so that one made after it is not taken for
/// older: the count of presence sent, and the clock's start.
#[derive(Default)]
pub(crate) struct Voice {
    seq: u64,
    start: Option<Instant>,
}

struct Inner {
    side: Side,
    transport: Box<dyn Transport>,
    name: String,
    session: SyncSession,
    start: Instant,
    /// When the last flush was, and when presence was last sent.
    flushed: Option<u64>,
    said: u64,
    moved: bool,
    failed: bool,
    closed: bool,
    told: LinkState,
    /// The flush to come, and when.
    next: Option<(u64, Task<()>)>,
    _events: Subscription,
}

impl EventEmitter<LinkState> for Inner {}

impl Link {
    fn join(side: Side, transport: Box<dyn Transport>, name: &str, cx: &mut App) -> Self {
        let now = cx.background_executor().now();
        let start = side.voice(cx, |voice| *voice.start.get_or_insert(now));
        let budget = transport.frame_budget();
        let millis = now.saturating_duration_since(start).as_millis() as u64;
        let session = side.read(cx, |store| SyncSession::new(store, budget, millis));
        let name = name.to_owned();
        let inner = cx.new(|cx| {
            let _events = match &side {
                Side::Editor(editor) => {
                    cx.subscribe(&editor.inner, |link: &mut Inner, _, change: &Change, cx| {
                        link.changed(change, cx);
                    })
                }
                Side::Agent(held) => {
                    cx.subscribe(held, |link: &mut Inner, _, _: &agent::Edited, cx| {
                        link.moved = true;
                        link.wake(cx);
                    })
                }
            };
            cx.on_release(|link: &mut Inner, cx| link.leave(cx)).detach();
            let mut inner = Inner {
                side,
                transport,
                name,
                session,
                start,
                flushed: None,
                said: millis,
                moved: true,
                failed: false,
                closed: false,
                told: LinkState::Connecting,
                next: None,
                _events,
            };
            inner.wake(cx);
            inner
        });
        Link { inner }
    }
}

impl Inner {
    fn now(&self, cx: &App) -> u64 {
        let now = cx.background_executor().now();
        now.saturating_duration_since(self.start).as_millis() as u64
    }

    fn changed(&mut self, change: &Change, cx: &mut Context<Self>) {
        match change {
            // Another document, under another replica: join anew.
            Change::Loaded => {
                let (budget, now) = (self.transport.frame_budget(), self.now(cx));
                self.session = self.side.read(cx, |store| SyncSession::new(store, budget, now));
                self.moved = true;
            }
            Change::Edited | Change::Selection => self.moved = true,
            Change::Merged => {}
            _ => return,
        }
        self.wake(cx);
    }

    fn receive(&mut self, frame: &[u8], cx: &mut Context<Self>) {
        if self.closed {
            return;
        }
        let now = self.now(cx);
        match self.session.receive(frame, now) {
            // Bytes that do not merge are asked for again.
            Some(Incoming::Update(bytes)) => drop(self.side.merge(&bytes, cx)),
            Some(Incoming::Presence(bytes)) => self.side.peers(cx, |state, cx| {
                state.receive_presence(&bytes, now, cx);
            }),
            // It may count its presence from the start again.
            Some(Incoming::Hello(replica)) => {
                self.side.peers(cx, |state, cx| {
                    state.remove_peer(replica, cx);
                });
                self.moved = true;
            }
            _ => {}
        }
        self.tell(cx);
        self.wake(cx);
    }

    /// Sees to it that a flush comes when the next is due.
    fn wake(&mut self, cx: &mut Context<Self>) {
        if self.closed {
            return;
        }
        let now = self.now(cx);
        let mut due = self.side.read(cx, |store| self.session.next_flush(store));
        if !self.session.peers().is_empty() {
            due = due.min(self.said.saturating_add(PRESENCE_BEAT));
        }
        if self.moved {
            due = 0;
        }
        let gap = if self.failed { RETRY } else { FRAME };
        let soonest = self.flushed.map_or(now, |at| at.saturating_add(gap));
        let due = due.max(soonest).max(now);
        if self.next.as_ref().is_some_and(|(at, _)| *at <= due) {
            return;
        }
        let timer = cx.background_executor().timer(Duration::from_millis(due - now));
        let task = cx.spawn(async move |link, cx| {
            timer.await;
            let _ = link.update(cx, |link, cx| {
                link.next = None;
                link.flush(cx);
            });
        });
        self.next = Some((due, task));
    }

    fn flush(&mut self, cx: &mut Context<Self>) {
        if self.closed {
            return;
        }
        let now = self.now(cx);
        self.flushed = Some(now);
        self.side.peers(cx, |state, cx| {
            state.expire_presence(now, PRESENCE_LOST, cx);
        });
        if self.moved || now.saturating_sub(self.said) >= PRESENCE_BEAT {
            let bytes = self.side.presence(&self.name, cx);
            self.session.send_presence(bytes);
            (self.moved, self.said) = (false, now);
        }
        let frames = self.side.read(cx, |store| self.session.flush(store, now));
        self.failed = frames.is_err();
        for frame in frames.unwrap_or_default() {
            self.transport.send(frame);
        }
        self.tell(cx);
        self.wake(cx);
    }

    /// Tells subscribers of a state they have not been told of.
    fn tell(&mut self, cx: &mut Context<Self>) {
        let state = match self.side.read(cx, |store| self.session.state(store)) {
            _ if self.closed => LinkState::Closed,
            _ if self.failed => LinkState::Behind,
            SyncState::Connecting => LinkState::Connecting,
            SyncState::Live => LinkState::Live,
            SyncState::Behind => LinkState::Behind,
        };
        if state != self.told {
            self.told = state;
            cx.emit(state);
            cx.notify();
        }
    }

    fn leave(&mut self, cx: &mut App) {
        if std::mem::replace(&mut self.closed, true) {
            return;
        }
        self.next = None;
        let now = self.now(cx);
        // What was edited since the last flush goes too.
        let bytes = self.side.farewell(&self.name, cx);
        self.session.send_presence(bytes);
        while let Ok(frames) = self.side.read(cx, |store| self.session.flush(store, now)) {
            if frames.is_empty() {
                break;
            }
            frames.into_iter().for_each(|frame| self.transport.send(frame));
        }
        let peers = self.session.peers();
        self.side.peers(cx, |state, cx| {
            for replica in peers {
                state.remove_peer(replica, cx);
            }
        });
    }
}
