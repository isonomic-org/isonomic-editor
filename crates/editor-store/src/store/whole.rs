// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The whole document through a shared reference: every cell read,
//! for exporting from a store whose rows are not all read yet (B36),
//! where the caller cannot read them into the store first.

use editor_model::Document;

use super::Store;

impl Store {
    /// The document with every cell read, as a fresh load that reads
    /// every cell shows it, without changing this store. While no row
    /// is pending (see [`Store::pending`]) it is the snapshot, at no
    /// cost. Otherwise the replica is copied and read whole, which costs
    /// about as much as opening it again, so a caller that holds the
    /// store mutably reads with [`Store::read_all`] or
    /// [`Store::read_table`] instead. Revisions in it are its own; it is
    /// for reading, as an export, a copy or a search does.
    pub fn whole(&self) -> Document {
        if !self.pending() {
            return self.snapshot();
        }
        let mut copy = Self::assemble(self.doc.fork(), self.registry.clone(), self.limits.clone());
        copy.read_tree(false);
        copy.snapshot
    }
}
