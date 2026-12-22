// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The guard around an app's block views (B27): every call is timed
//! with the clock the editor is given and runs behind a catch of the
//! unwind. A view that panics, or that is too slow in three frames in a
//! row, costs its type its view in this editor; the data is never
//! touched. Faults are recorded once per type and kind of fault, with
//! a count.

use std::any::TypeId;
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use editor_model::{BlockId, BlockKind, Document};
use ui::AnyEntity;

/// A call to a view that takes longer than this is counted.
pub const RENDER_BUDGET: Duration = Duration::from_millis(1);

/// A call that takes longer than this is a strike.
pub const RENDER_STRIKE: Duration = Duration::from_millis(50);

/// Strikes in this many different frames in a row, or this many
/// panics, suspend a type.
pub const STRIKES_TO_SUSPEND: u32 = 3;

/// Where the editor reads the time to measure a view's calls.
pub trait Clock: 'static {
    /// The time since some fixed point; it never goes back.
    fn now(&self) -> Duration;
}

/// The machine's monotonic clock.
#[derive(Clone, Copy, Debug)]
pub struct SystemClock {
    start: Instant,
}

impl Default for SystemClock {
    fn default() -> Self {
        Self { start: Instant::now() }
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Duration {
        self.start.elapsed()
    }
}

/// A clock that moves only when it is told to, for tests: clones share
/// one time.
#[derive(Clone, Debug, Default)]
pub struct ManualClock {
    now: Rc<Cell<Duration>>,
}

impl ManualClock {
    pub fn new() -> Self {
        Self::default()
    }

    /// Moves the time on by `by`.
    pub fn advance(&self, by: Duration) {
        self.now.set(self.now.get().saturating_add(by));
    }
}

impl Clock for ManualClock {
    fn now(&self) -> Duration {
        self.now.get()
    }
}

/// What went wrong in a view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FaultKind {
    /// A call panicked; the block was drawn as an unknown block, or,
    /// for a type with text, as its text alone.
    Panicked,
    /// A call took longer than [`RENDER_BUDGET`].
    Slow,
    /// A call took longer than [`RENDER_STRIKE`].
    Stalled,
    /// The type's blocks are drawn as unknown blocks, or, for a type
    /// with text, as their text alone, until it is resumed.
    Suspended,
    /// A call to the host, or the future it gave, panicked; it counted
    /// as a denial. The fault's `kind` is empty: it is no block type's.
    Host,
}

/// One kind of fault of one type, and how often it happened.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Fault {
    pub kind: BlockKind,
    pub fault: FaultKind,
    pub count: u32,
}

/// What the guard keeps for one type.
#[derive(Default)]
struct TypeRecord {
    /// Frames with a strike, in a row.
    streak: u32,
    last_strike: Option<u64>,
    /// The last frame with a call that was not a strike.
    last_clean: Option<u64>,
    panics: u32,
    suspended: bool,
}

/// One editor's record of its views: faults, suspended types, blocks
/// whose view panicked, and each block's view state.
#[derive(Default)]
pub struct Guard {
    frame: u64,
    keep_slow: bool,
    types: HashMap<BlockKind, TypeRecord>,
    /// Blocks whose view panicked, with their revision then: drawn as
    /// unknown blocks until it changes.
    panicked: HashMap<BlockId, (BlockKind, u64)>,
    faults: Vec<Fault>,
    /// Faults recorded for the first time, not yet sent.
    fresh: Vec<Fault>,
    states: HashMap<(BlockId, TypeId), AnyEntity>,
    /// Blocks drawn by their view this frame.
    drawn: Vec<BlockId>,
}

impl Guard {
    /// A guard that suspends slow types unless `keep_slow`.
    pub fn new(keep_slow: bool) -> Self {
        Self { keep_slow, ..Self::default() }
    }

    /// Starts a frame of `doc`: blocks that changed since their view
    /// panicked get another try, and the state of blocks that left the
    /// document is dropped.
    pub fn begin_frame(&mut self, doc: &Document) {
        self.frame += 1;
        self.drawn.clear();
        self.panicked.retain(|id, (_, rev)| doc.contains(*id) && doc.rev(*id) == *rev);
        self.states.retain(|(id, _), _| doc.get(*id).is_some());
    }

    /// Whether block `id` is to be drawn by its view, that of `kind`,
    /// this frame.
    pub fn shows(&self, kind: &BlockKind, id: BlockId) -> bool {
        !self.is_suspended(kind) && !self.panicked.contains_key(&id)
    }

    pub fn is_suspended(&self, kind: &BlockKind) -> bool {
        self.types.get(kind).is_some_and(|record| record.suspended)
    }

    /// Lets a suspended type's view draw again, and gives blocks whose
    /// view panicked another try. `true` when it was suspended.
    pub fn resume(&mut self, kind: &BlockKind) -> bool {
        self.panicked.retain(|_, (of, _)| of != kind);
        let Some(record) = self.types.get_mut(kind) else { return false };
        let was = record.suspended;
        *record = TypeRecord::default();
        was
    }

    pub fn faults(&self) -> &[Fault] {
        &self.faults
    }

    /// Faults recorded for the first time since the last call.
    pub fn take_fresh(&mut self) -> Vec<Fault> {
        std::mem::take(&mut self.fresh)
    }

    /// Whether block `id` was drawn by its view in the last frame.
    pub fn drew(&self, id: BlockId) -> bool {
        self.drawn.contains(&id)
    }

    pub(crate) fn drawn(&mut self, id: BlockId) {
        self.drawn.push(id);
    }

    fn record(&mut self, kind: &BlockKind, fault: FaultKind) {
        match self.faults.iter_mut().find(|f| f.kind == *kind && f.fault == fault) {
            Some(known) => known.count = known.count.saturating_add(1),
            None => {
                let fault = Fault { kind: kind.clone(), fault, count: 1 };
                self.fresh.push(fault.clone());
                self.faults.push(fault);
            }
        }
    }

    fn suspend(&mut self, kind: &BlockKind) {
        let record = self.types.entry(kind.clone()).or_default();
        if !record.suspended {
            record.suspended = true;
            self.record(kind, FaultKind::Suspended);
        }
    }

    /// A call of `kind`'s view for block `id`, at revision `rev`,
    /// panicked.
    pub fn panicked(&mut self, kind: &BlockKind, id: BlockId, rev: u64) {
        self.panicked.insert(id, (kind.clone(), rev));
        self.record(kind, FaultKind::Panicked);
        let record = self.types.entry(kind.clone()).or_default();
        record.panics = record.panics.saturating_add(1);
        if record.panics >= STRIKES_TO_SUSPEND {
            self.suspend(kind);
        }
    }

    /// A call to the host panicked.
    pub(crate) fn host_panicked(&mut self) {
        self.record(&BlockKind::new(""), FaultKind::Host);
    }

    /// A call for a block of `kind` returned after `took`.
    pub fn timed(&mut self, kind: &BlockKind, took: Duration) {
        if took > RENDER_BUDGET {
            self.record(kind, FaultKind::Slow);
        }
        let frame = self.frame;
        let record = self.types.entry(kind.clone()).or_default();
        if took <= RENDER_STRIKE {
            if record.last_strike != Some(frame) {
                record.last_clean = Some(frame);
            }
            return;
        }
        if record.last_strike == Some(frame) {
            return;
        }
        // A frame since the last strike with no strike in it breaks
        // the row.
        let broken = record.last_clean.is_some_and(|clean| {
            clean != frame && record.last_strike.is_none_or(|strike| clean > strike)
        });
        record.streak = if broken { 1 } else { record.streak + 1 };
        record.last_strike = Some(frame);
        let suspend = record.streak >= STRIKES_TO_SUSPEND && !self.keep_slow;
        self.record(kind, FaultKind::Stalled);
        if suspend {
            self.suspend(kind);
        }
    }

    /// The view state of type `T` for block `id`, if it was made.
    pub(crate) fn state(&self, id: BlockId, ty: TypeId) -> Option<AnyEntity> {
        self.states.get(&(id, ty)).cloned()
    }

    pub(crate) fn keep_state(&mut self, id: BlockId, ty: TypeId, entity: AnyEntity) {
        self.states.insert((id, ty), entity);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind() -> BlockKind {
        BlockKind::new("acme.poll")
    }

    fn frames(guard: &mut Guard, took: &[u64]) {
        let doc = Document::new(editor_blocks::Specs::standard().registry());
        for ms in took {
            guard.begin_frame(&doc);
            guard.timed(&kind(), Duration::from_millis(*ms));
        }
    }

    #[test]
    fn strikes_in_three_frames_in_a_row_suspend() {
        let mut guard = Guard::new(false);
        frames(&mut guard, &[60, 60]);
        assert!(!guard.is_suspended(&kind()));
        frames(&mut guard, &[60]);
        assert!(guard.is_suspended(&kind()));
        assert!(guard.resume(&kind()));
        assert!(!guard.is_suspended(&kind()));
    }

    #[test]
    fn a_frame_without_a_strike_breaks_the_row() {
        let mut guard = Guard::new(false);
        frames(&mut guard, &[60, 60, 0, 60, 60]);
        assert!(!guard.is_suspended(&kind()));
        frames(&mut guard, &[60]);
        assert!(guard.is_suspended(&kind()));
    }

    #[test]
    fn keep_slow_counts_but_never_suspends() {
        let mut guard = Guard::new(true);
        frames(&mut guard, &[60, 60, 60, 60, 2]);
        assert!(!guard.is_suspended(&kind()));
        let counts: Vec<_> = guard.faults().iter().map(|f| (f.fault, f.count)).collect();
        assert_eq!(counts, vec![(FaultKind::Slow, 5), (FaultKind::Stalled, 4)]);
        assert_eq!(guard.take_fresh().len(), 2, "each kind is sent once");
        assert!(guard.take_fresh().is_empty());
    }
}
