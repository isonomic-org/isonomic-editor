// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What find has searched, block by block, so that a document is not
//! searched whole again for every edit or step (B20).
//!
//! Each block's matches are kept with the block's revision when it was
//! searched. Looking again searches only the blocks whose revision moved
//! since, and those not searched yet; a table is always searched again,
//! since reading its rows changes what it holds. A new query, or a new
//! generation of the store, starts again.
//!
//! In a large document a new query searches the blocks from the
//! selection on at once, and the rest on a background task over the
//! snapshot of the moment. Until that answer comes the matches are the
//! ones found so far and the search is not complete. The answer is
//! taken only by the search that asked for it; blocks edited meanwhile
//! have moved on and are searched again then, and blocks added
//! meanwhile are searched then too.

use std::collections::HashMap;
use std::fmt;

use editor_commands::{Found, Needle};
use editor_model::{BlockId, Document, Selection};
use ui::{AppContext as _, Context, Task};

use crate::EditorState;
use crate::find_reads::{Order, Spot};

/// Blocks from which a new query searches most of the document in the
/// background.
pub const BACKGROUND_FROM: usize = 2_000;
/// Blocks searched at once, from the selection's on, when the rest is
/// searched in the background.
pub const NEAR: usize = 256;

/// The matches of one query, block by block.
pub(crate) struct Searched {
    generation: u64,
    needle: Needle,
    /// A block's revision when it was searched, and its matches.
    blocks: HashMap<BlockId, (u64, Vec<Found>)>,
    /// Whether every block has been searched once; not while the
    /// background search is under way.
    whole: bool,
    /// Names the search the background answer is for.
    ticket: u64,
    /// The background search, dropped with the search.
    task: Option<Task<()>>,
    /// How many blocks have been searched, for tests.
    pub(crate) count: usize,
}

impl Default for Searched {
    /// Nothing to look for, so nothing left to search.
    fn default() -> Self {
        Self {
            generation: 0,
            needle: Needle::default(),
            blocks: HashMap::new(),
            whole: true,
            ticket: 0,
            task: None,
            count: 0,
        }
    }
}

impl Clone for Searched {
    /// A copy holds what was found; the background search stays with
    /// the original.
    fn clone(&self) -> Self {
        Self {
            generation: self.generation,
            needle: self.needle.clone(),
            blocks: self.blocks.clone(),
            whole: self.whole,
            ticket: self.ticket,
            task: None,
            count: self.count,
        }
    }
}

impl fmt::Debug for Searched {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Searched")
            .field("blocks", &self.blocks.len())
            .field("whole", &self.whole)
            .field("count", &self.count)
            .finish()
    }
}

impl PartialEq for Searched {
    /// What was searched is how the matches were found, not what they
    /// are: two searches with the same matches are equal.
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Searched {
    pub(crate) fn whole(&self) -> bool {
        self.whole
    }

    fn holds(&self, generation: u64, needle: &Needle) -> bool {
        self.generation == generation && &self.needle == needle
    }

    /// Starts again for `needle`, dropping any background search.
    fn restart(&mut self, generation: u64, needle: Needle, whole: bool) {
        self.generation = generation;
        self.needle = needle;
        self.blocks.clear();
        self.whole = whole;
        self.ticket += 1;
        self.task = None;
    }

    /// The matches of one block, searched again when it moved on.
    fn block(&mut self, doc: &Document, id: BlockId) -> &[Found] {
        let rev = doc.rev(id);
        let table = doc.get(id).is_some_and(|block| block.content.table().is_some());
        let kept = self.blocks.get(&id).is_some_and(|(at, _)| *at == rev && !table);
        if !kept {
            self.count += 1;
            self.blocks.insert(id, (rev, self.needle.find_in(doc, id)));
        }
        &self.blocks[&id].1
    }

    /// Every match known, in document order, after searching again what
    /// changed. While the background search is under way only blocks
    /// already searched are looked at.
    fn matches(&mut self, doc: &Document) -> Vec<Found> {
        let mut matches = Vec::new();
        for id in doc.flat() {
            if self.whole || self.blocks.contains_key(&id) {
                matches.extend_from_slice(self.block(doc, id));
            }
        }
        if self.blocks.len() > doc.len() {
            self.blocks.retain(|id, _| doc.contains(*id));
        }
        matches
    }
}

impl EditorState {
    /// Every match of `query` known, in document order, searching only
    /// what changed since the last search for it.
    pub(crate) fn search(&mut self, query: &str) -> Vec<Found> {
        let doc = self.snapshot();
        let generation = self.store.generation();
        let needle = Needle::new(query);
        if needle.is_empty() {
            return Vec::new();
        }
        let mut searched = self.take_searched();
        if !searched.holds(generation, &needle) {
            searched.restart(generation, needle, true);
        }
        let matches = searched.matches(&doc);
        self.put_searched(searched);
        matches
    }

    /// Starts a search of `query` that leaves most of a large document
    /// to the background: the blocks from the selection's on are
    /// searched now. `None` when the document is small, when the query
    /// is already being searched, or when table rows are still to be
    /// read (find reads them as it goes, B36); the caller then searches
    /// it all at once.
    pub(crate) fn search_near(
        &mut self,
        query: &str,
        cx: &mut Context<Self>,
    ) -> Option<(Searched, Vec<Found>)> {
        let doc = self.snapshot();
        let generation = self.store.generation();
        let needle = Needle::new(query);
        let mut searched = self.take_searched();
        let small = doc.len() < BACKGROUND_FROM || needle.is_empty() || self.store.pending();
        if small || searched.holds(generation, &needle) {
            self.put_searched(searched);
            return None;
        }
        searched.restart(generation, needle.clone(), false);
        let flat = doc.flat();
        let from = self.selection.head().map(|at| at.block).or(self.selection.table());
        let from = from.and_then(|id| flat.iter().position(|one| *one == id)).unwrap_or(0);
        let near = &flat[from..flat.len().min(from + NEAR)];
        let mut matches = Vec::new();
        for id in near {
            matches.extend_from_slice(searched.block(&doc, *id));
        }
        let rest: Vec<BlockId> = flat.iter().copied().filter(|id| !near.contains(id)).collect();
        let (ticket, selection) = (searched.ticket, self.selection.clone());
        let searching = cx.background_spawn(async move {
            let found = rest.into_iter().map(|id| (id, doc.rev(id), needle.find_in(&doc, id)));
            found.collect::<Vec<_>>()
        });
        searched.task = Some(cx.spawn(async move |this, cx| {
            let found = searching.await;
            let _ = this.update(cx, |state, cx| state.searched_rest(ticket, found, selection, cx));
        }));
        Some((searched, matches))
    }

    /// Takes the background search's answer, when it is for the search
    /// still open, and looks again with it. The current match stays; with
    /// none and the selection where it was, the first match after the
    /// selection is selected.
    fn searched_rest(
        &mut self,
        ticket: u64,
        found: Vec<(BlockId, u64, Vec<Found>)>,
        selection: Selection,
        cx: &mut Context<Self>,
    ) {
        let Some(find) = self.find.as_mut().filter(|find| find.searched.ticket == ticket) else {
            return;
        };
        let searched = &mut find.searched;
        searched.count += found.len();
        for (id, rev, matches) in found {
            // A block searched since, on a newer snapshot, keeps that.
            searched.blocks.entry(id).or_insert((rev, matches));
        }
        searched.whole = true;
        searched.task = None;
        let unmoved = self.selection == selection;
        self.refind();
        let doc = self.snapshot();
        let Some(find) = self.find.as_mut().filter(|find| find.current.is_none()) else {
            self.say_found();
            cx.notify();
            return;
        };
        if unmoved && !find.matches.is_empty() {
            let mut order = Order::new(&doc);
            let start = order.of_selection(&self.selection).map(Spot::before);
            let from = start.unwrap_or(Spot::START);
            find.current = crate::find::next_from(&mut order, &find.matches, from, true);
            self.select_found(cx);
        }
        self.say_found();
        cx.notify();
    }

    fn take_searched(&mut self) -> Searched {
        self.find.as_mut().map(|find| std::mem::take(&mut find.searched)).unwrap_or_default()
    }

    fn put_searched(&mut self, searched: Searched) {
        if let Some(find) = self.find.as_mut() {
            find.searched = searched;
        } else {
            self.find = Some(crate::find::Find { searched, ..Default::default() });
        }
    }
}
