// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! One undo history over several documents (B53): a page and the shared
//! documents shown in it. Each store keeps its own steps; the stores of
//! one history number them from one count, so the latest is known.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use super::Store;

/// The count several stores number their undo steps from. Cheap to
/// clone: a clone is the same history.
#[derive(Clone, Debug, Default)]
pub struct JointHistory(Arc<Counts>);

#[derive(Debug, Default)]
struct Counts {
    ticks: AtomicU64,
    /// The latest step recorded or done again, in any of the stores.
    last: AtomicU64,
    /// The latest change made here: what was undone before it, in any of
    /// the stores, is not done again.
    cut: AtomicU64,
}

impl JointHistory {
    pub(super) fn tick(&self) -> u64 {
        self.0.ticks.fetch_add(1, Relaxed) + 1
    }

    /// A number for a step that is now the latest.
    pub(super) fn step(&self) -> u64 {
        let at = self.tick();
        self.0.last.store(at, Relaxed);
        at
    }

    /// A change was made: nothing undone before it comes back.
    pub(super) fn cut(&self) {
        self.0.cut.store(self.tick(), Relaxed);
    }

    /// Whether step `at` is the latest in any of the stores, so that
    /// typing may go on with it.
    pub(super) fn is_last(&self, at: u64) -> bool {
        self.0.last.load(Relaxed) == at
    }

    pub(super) fn is_past(&self, undone: u64) -> bool {
        undone < self.0.cut.load(Relaxed)
    }

    /// The place among `stores` of the one whose last step is the latest:
    /// the one to undo in. `None` when none has a step.
    pub fn next_undo<'a>(stores: impl IntoIterator<Item = &'a Store>) -> Option<usize> {
        latest(stores.into_iter().map(|store| store.steps.back().map(|step| step.at)))
    }

    /// The place among `stores` of the one whose step was undone last:
    /// the one to redo in. `None` when none has one to redo.
    pub fn next_redo<'a>(stores: impl IntoIterator<Item = &'a Store>) -> Option<usize> {
        let undone = |store: &Store| store.undone.last().map(|step| step.at);
        latest(stores.into_iter().map(|store| undone(store).filter(|_| store.can_redo())))
    }
}

fn latest(ats: impl Iterator<Item = Option<u64>>) -> Option<usize> {
    let known = ats.enumerate().filter_map(|(place, at)| Some((at?, place)));
    known.max().map(|(_, place)| place)
}

impl Store {
    /// The history this store numbers its steps in: its own, until it
    /// is given another store's.
    pub fn joint_history(&self) -> &JointHistory {
        &self.joint
    }

    /// Numbers the steps from now on in `history`, with those of the
    /// other stores that share it. Steps it already has are the latest.
    pub fn join_history(&mut self, history: &JointHistory) {
        self.joint = history.clone();
        self.steps.iter_mut().for_each(|step| step.at = history.step());
        self.undone.clear();
    }
}
