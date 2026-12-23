// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding and replacing text, in blocks and in table cells: the
//! matches the state holds, and how it steps through them. The bar the
//! view shows is in `find_bar`.
//!
//! Finding reads no more table rows than it needs (B36): it searches
//! what is read, then reads the rows not read yet between the selection
//! and the match it goes to, and looks again, so the match it selects
//! is the one a search of every cell selects. The rows left are read in
//! the background as ever, and each slice read looks again; until the
//! last one, the matches are not all known ([`Find::complete`]).

use std::ops::Range;

use editor_commands::{self as cmd, Found, FoundIn};
use editor_model::Selection;
use ui::Context;

use crate::EditorState;
use crate::find_reads::{Order, Spot};
use crate::find_search::Searched;
use crate::lazy_rows::IDLE_BUDGET;

/// What is being looked for and where it was found.
#[derive(Clone, Debug, PartialEq)]
pub struct Find {
    pub(crate) query: String,
    pub(crate) matches: Vec<Found>,
    pub(crate) current: Option<usize>,
    pub(crate) complete: bool,
    pub(crate) searched: Searched,
}

impl Default for Find {
    fn default() -> Self {
        Self {
            query: String::new(),
            matches: Vec::new(),
            current: None,
            complete: true,
            searched: Searched::default(),
        }
    }
}

impl Find {
    pub fn query(&self) -> &str {
        &self.query
    }

    /// Every match, in document order: in a table, cell by cell, row by
    /// row.
    pub fn matches(&self) -> &[Found] {
        &self.matches
    }

    /// The place among the matches of the one that is selected.
    pub fn current(&self) -> Option<usize> {
        self.current
    }

    /// Whether every cell has been searched. While table rows are still
    /// being read, the matches in them are not listed yet; the match
    /// find goes to is right all the same.
    pub fn complete(&self) -> bool {
        self.complete
    }

    /// The place among the matches and how many there are, as the bar
    /// shows it and as it is said to assistive technology: "3 of 12",
    /// "12 found", "No matches", with "searching" while there may be
    /// more. Empty while nothing is looked for.
    pub fn summary(&self) -> String {
        if self.query.is_empty() {
            return String::new();
        }
        let known = match (self.current, self.matches.len()) {
            (_, 0) if !self.complete => return "Searching".to_owned(),
            (_, 0) => "No matches".to_owned(),
            (Some(at), total) => format!("{} of {total}", at + 1),
            (None, total) => format!("{total} found"),
        };
        if self.complete { known } else { format!("{known}, searching") }
    }

    /// How many times a block has been searched since the search
    /// opened. For tests.
    #[doc(hidden)]
    pub fn blocks_searched(&self) -> usize {
        self.searched.count
    }
}

/// The match after `from`, or before it, going round at the ends.
pub(crate) fn next_from(
    order: &mut Order,
    matches: &[Found],
    from: Spot,
    forward: bool,
) -> Option<usize> {
    let after = matches.partition_point(|found| order.of_found(found) <= from);
    match forward {
        true => (after < matches.len()).then_some(after).or((!matches.is_empty()).then_some(0)),
        false => {
            let before = matches.partition_point(|found| order.of_found(found) < from);
            before.checked_sub(1).or(matches.len().checked_sub(1))
        }
    }
}

impl EditorState {
    /// What is being looked for, while the search is open.
    pub fn found(&self) -> Option<&Find> {
        self.find.as_ref()
    }

    /// Looks for `query`, ignoring case, in blocks and in cells, and
    /// selects the first match at or after the selection. An empty
    /// query finds nothing and keeps the search open.
    pub fn find(&mut self, query: &str, cx: &mut Context<Self>) {
        let doc = self.snapshot();
        let mut order = Order::new(&doc);
        // The first match that does not start before the selection: one
        // at the selection counts, so `from` is just before it.
        let start = order.of_selection(&self.selection).map(Spot::before);
        match self.search_near(query, cx) {
            // A large document: only the blocks from the selection's on
            // are searched yet, so a match before the selection, which
            // going round would give, may not be the right one.
            Some((searched, matches)) => {
                let from = start.unwrap_or(Spot::START);
                let current = next_from(&mut order, &matches, from, true)
                    .filter(|at| order.of_found(&matches[*at]) > from);
                let query = query.to_owned();
                self.find = Some(Find { query, matches, current, complete: false, searched });
            }
            None => self.seek(query, start, true),
        }
        self.select_found(cx);
        self.say_found();
        cx.notify();
    }

    /// Selects the match after the current one, or the one before it,
    /// going round at the ends.
    pub fn find_next(&mut self, forward: bool, cx: &mut Context<Self>) {
        // Nothing to look for: nothing to read or select.
        let Some(find) = self.find.as_ref().filter(|find| !find.query.is_empty()) else { return };
        let query = find.query.clone();
        let doc = self.snapshot();
        let mut order = Order::new(&doc);
        // With no match selected, from the start, or back from the end.
        let from = match find.current.and_then(|at| find.matches.get(at)) {
            Some(found) => order.of_found(found),
            None if forward => Spot::START,
            None => Spot::END,
        };
        if find.matches.is_empty() && find.complete {
            self.say_found();
            cx.notify();
            return;
        }
        self.seek(&query, Some(from), forward);
        self.select_found(cx);
        self.say_found();
        cx.notify();
    }

    /// Finds `query` and makes current the match after `from`, or
    /// before it, reading the table rows between them first; from the
    /// start of the document when `from` is `None`.
    fn seek(&mut self, query: &str, from: Option<Spot>, forward: bool) {
        if query.is_empty() {
            // An empty query finds nothing, so no row is read for it.
            self.install(String::new(), Vec::new(), None);
            return;
        }
        let from = from.unwrap_or(Spot::START);
        // Each round reads rows not read yet between `from` and the match
        // it would go to, the nearest first, and looks again: a match the
        // reading turns up lies nearer, so the rows still to read only
        // get fewer. The slices grow, so a match far off, or none, costs
        // a few searches; once no row is left between, the match is the
        // one a search of every cell gives.
        let mut budget = IDLE_BUDGET;
        // The slices double, so this bound is far past any document; it
        // only keeps a row that would not read from holding find.
        for _ in 0..64 {
            let matches = self.search(query);
            let doc = self.snapshot();
            let mut order = Order::new(&doc);
            let current = next_from(&mut order, &matches, from, forward);
            let to = current.and_then(|at| matches.get(at)).map(|found| order.of_found(found));
            let read = self.read_toward(&mut order, (from, to), forward, budget);
            self.install(query.to_owned(), matches, current);
            if !read {
                break;
            }
            budget = budget.saturating_mul(2);
        }
    }

    /// Replaces the selected match with `with`, then selects the next
    /// match after it. When the selection is not a match, it selects
    /// the next match from there and replaces nothing, so what changes
    /// has been seen first.
    pub fn replace_found(&mut self, with: &str, cx: &mut Context<Self>) -> bool {
        let Some(find) = &self.find else { return false };
        let query = find.query.clone();
        let doc = self.snapshot();
        let selected = cmd::selection_found(&doc, &self.selection);
        let found = find.current.and_then(|at| find.matches.get(at)).cloned();
        let Some(found) = found.filter(|found| selected.as_ref() == Some(found)) else {
            self.find(&query, cx);
            return false;
        };
        if !self.run(cmd::replace_found(&doc, &[found], with), cx) {
            return false;
        }
        self.find(&query, cx);
        true
    }

    /// Replaces every match with `with`, in blocks and cells, as one
    /// undo step. Every cell is read first, so none is left out. Returns
    /// how many were replaced: the matches that could still be
    /// replaced, or none when the change was refused.
    pub fn replace_all_found(&mut self, with: &str, cx: &mut Context<Self>) -> usize {
        let Some(find) = &self.find else { return 0 };
        let query = find.query.clone();
        self.read_every_cell();
        let doc = self.snapshot();
        let matches = cmd::find_all(&doc, &query);
        let replaced: usize =
            cmd::replaceable_found(&doc, &matches).iter().map(|(_, ranges)| ranges.len()).sum();
        if !self.run(cmd::replace_found(&doc, &matches, with), cx) {
            self.refind();
            return 0;
        }
        self.find(&query, cx);
        if replaced > 0 {
            let noun = if replaced == 1 { "match" } else { "matches" };
            self.announce(format!("Replaced {replaced} {noun}"));
        }
        replaced
    }

    /// Says where find is among its matches to assistive technology
    /// (B15), which does not see the bar's count change.
    pub(crate) fn say_found(&mut self) {
        let said = self.find.as_ref().map(Find::summary).unwrap_or_default();
        if !said.is_empty() {
            self.announce(said);
        }
    }

    /// Looks again once more table rows were read, and says the result
    /// when that was the last of them.
    pub(crate) fn refind_read(&mut self) {
        let searching = self.find.as_ref().is_some_and(|find| !find.complete);
        self.refind();
        if searching && self.find.as_ref().is_some_and(|find| find.complete) {
            self.say_found();
        }
    }

    /// Whether the search is open and the selection is its current
    /// match: a selection made by the search, not by the pointer or
    /// the keys in the text.
    pub fn selection_is_found(&self) -> bool {
        let Some(find) = &self.find else { return false };
        let Some(found) = find.current.and_then(|at| find.matches.get(at)) else {
            return false;
        };
        let doc = self.snapshot();
        cmd::selection_found(&doc, &self.selection).as_ref() == Some(found)
    }

    /// Closes the search. The selection stays on the last match.
    pub fn end_find(&mut self, cx: &mut Context<Self>) {
        if self.find.take().is_some() {
            cx.notify();
        }
    }

    /// Looks again after the document changed, or more of it was read.
    /// The current match is the one the selection still covers, if
    /// there is one.
    pub(crate) fn refind(&mut self) {
        let Some(find) = &self.find else { return };
        let query = find.query.clone();
        let matches = self.search(&query);
        let doc = self.snapshot();
        let selected = cmd::selection_found(&doc, &self.selection);
        let current = selected.and_then(|one| matches.iter().position(|found| *found == one));
        self.install(query, matches, current);
    }

    /// Sets what is found, keeping what was searched. The search is
    /// complete when every block was searched and every row read.
    fn install(&mut self, query: String, matches: Vec<Found>, current: Option<usize>) {
        let find = self.find.get_or_insert_with(Find::default);
        let complete = find.searched.whole() && !self.store.pending();
        let searched = std::mem::take(&mut find.searched);
        self.find = Some(Find { query, matches, current, complete, searched });
    }

    /// The selected text, when the selection is a range inside one
    /// block's text or one cell's.
    pub(crate) fn selected_text(&self) -> Option<String> {
        let doc = self.snapshot();
        if !matches!(self.selection, Selection::Text { .. } | Selection::CellText { .. }) {
            return None;
        }
        let (at, range): (FoundIn, Range<usize>) = cmd::selection_found(&doc, &self.selection)?;
        if range.is_empty() {
            return None;
        }
        match at {
            FoundIn::Block(id) => doc.get(id)?.content.text().get(range).map(str::to_owned),
            FoundIn::Cell { table, cell } => {
                let text = cmd::table_of(&doc, table)?.cell(cell)?;
                text.text().get(range).map(str::to_owned)
            }
        }
    }

    pub(crate) fn select_found(&mut self, cx: &mut Context<Self>) {
        let found = self.find.as_ref().and_then(|find| find.matches.get(find.current?)).cloned();
        match found {
            Some((FoundIn::Block(id), range)) => {
                self.select(Selection::range(id, range.start, range.end), cx)
            }
            Some((FoundIn::Cell { table, cell }, range)) => {
                self.select(Selection::cell_range(table, cell, range.start, range.end), cx)
            }
            None => {}
        }
    }
}
