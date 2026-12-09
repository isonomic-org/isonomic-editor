// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The text spans of a change summary.

use std::ops::Range;

use editor_model::{Changes, Document, is_grapheme_boundary, next_grapheme, prev_grapheme};

use super::Store;

impl Store {
    /// Fills in `changes.text` from the document as it was before the
    /// change, `old`, and as it is now.
    pub(super) fn with_text(&self, old: &Document, mut changes: Changes) -> Changes {
        changes.text = changes
            .changed
            .iter()
            .filter_map(|id| {
                let before = old.get(*id)?.content.text();
                let after = self.snapshot.get(*id)?.content.text();
                text_span(before, after).map(|span| (*id, span))
            })
            .collect();
        changes
    }
}

/// The span of `new` that covers everything that differs from `old`,
/// widened to grapheme boundaries: what comes before it and what comes
/// after it is the same in both. `None` when the texts are the same.
pub fn text_span(old: &str, new: &str) -> Option<Range<usize>> {
    if old == new {
        return None;
    }
    let (a, b) = (old.as_bytes(), new.as_bytes());
    let start = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    // The shared end may not reach into the shared start in either text.
    let room = a.len().min(b.len()) - start;
    let shared_end =
        a.iter().rev().zip(b.iter().rev()).take(room).take_while(|(x, y)| x == y).count();
    let end = b.len() - shared_end;
    let start = if is_grapheme_boundary(new, start) { start } else { prev_grapheme(new, start) };
    let end = if is_grapheme_boundary(new, end) { end } else { next_grapheme(new, end) };
    Some(start..end.max(start))
}

#[cfg(test)]
mod tests {
    use super::text_span;

    #[test]
    fn spans_cover_what_changed_and_no_more() {
        assert_eq!(text_span("abc", "abc"), None);
        assert_eq!(text_span("abc", "abXc"), Some(2..3));
        assert_eq!(text_span("abc", "ac"), Some(1..1));
        assert_eq!(text_span("", "x"), Some(0..1));
        assert_eq!(text_span("x", ""), Some(0..0));
        // Repeated letters: the shared end does not overlap the start.
        assert_eq!(text_span("aa", "aaa"), Some(2..3));
        assert_eq!(text_span("aaa", "aa"), Some(2..2));
        // A change inside a character or a grapheme covers all of it.
        assert_eq!(text_span("\u{e9}", "\u{e8}"), Some(0..2));
        assert_eq!(text_span("e\u{301}x", "e\u{300}x"), Some(0..3));
    }
}
