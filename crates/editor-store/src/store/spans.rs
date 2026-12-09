// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The text spans of a change summary.

use std::ops::Range;

use editor_model::{
    BlockId, CellKey, Changes, Document, is_grapheme_boundary, next_grapheme, prev_grapheme,
};

use super::Store;

impl Store {
    /// Fills in `changes.text` from the document as it was before the
    /// change, `old`, and as it is now.
    pub(super) fn with_text(&mut self, old: &Document, mut changes: Changes) -> Changes {
        changes.text = changes
            .changed
            .iter()
            .filter_map(|id| {
                let before = old.get(*id)?.content.text();
                let after = self.snapshot.get(*id)?.content.text();
                text_span(before, after).map(|span| (*id, span))
            })
            .collect();
        changes.cells = self.cell_spans(old, &changes);
        changes
    }

    /// One span per changed cell of the tables `changes` names, for the
    /// cells the change wrote or read again.
    fn cell_spans(
        &mut self,
        old: &Document,
        changes: &Changes,
    ) -> Vec<(BlockId, CellKey, Range<usize>)> {
        let touched = std::mem::take(&mut self.touched);
        let all = std::mem::take(&mut self.all_cells);
        let table =
            |doc: &Document, id: BlockId| doc.get(id).and_then(|b| b.content.table().cloned());
        let mut keys: Vec<(BlockId, CellKey)> = touched;
        if all {
            for id in &changes.changed {
                for doc in [old, &self.snapshot] {
                    if let Some(t) = table(doc, *id) {
                        keys.extend(t.filled_cells().into_iter().map(|(key, _)| (*id, key)));
                    }
                }
            }
        }
        let mut seen = std::collections::HashSet::new();
        keys.into_iter()
            .filter(|key| seen.insert(*key) && changes.changed.contains(&key.0))
            .filter_map(|(id, key)| {
                let text = |doc: &Document| {
                    doc.get(id)
                        .and_then(|b| b.content.table())
                        .and_then(|t| t.cell(key))
                        .map_or_else(String::new, |t| t.text().to_owned())
                };
                text_span(&text(old), &text(&self.snapshot)).map(|span| (id, key, span))
            })
            .collect()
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
    let start = shared_prefix(a, b);
    // The shared end may not reach into the shared start in either text.
    let room = a.len().min(b.len()) - start;
    let shared_end = shared_suffix(&a[a.len() - room..], &b[b.len() - room..]);
    let end = b.len() - shared_end;
    let start = if is_grapheme_boundary(new, start) { start } else { prev_grapheme(new, start) };
    let end = if is_grapheme_boundary(new, end) { end } else { next_grapheme(new, end) };
    Some(start..end.max(start))
}

/// How many bytes `a` and `b` share at the start, compared a block
/// at a time so a long text is scanned at memory speed.
fn shared_prefix(a: &[u8], b: &[u8]) -> usize {
    const STEP: usize = 64;
    let n = a.len().min(b.len());
    let mut i = 0;
    while i + STEP <= n && a[i..i + STEP] == b[i..i + STEP] {
        i += STEP;
    }
    i + a[i..n].iter().zip(&b[i..n]).take_while(|(x, y)| x == y).count()
}

/// How many bytes `a` and `b` share at the end, compared the same way.
fn shared_suffix(a: &[u8], b: &[u8]) -> usize {
    const STEP: usize = 64;
    let n = a.len().min(b.len());
    let (mut i, la, lb) = (0, a.len(), b.len());
    while i + STEP <= n && a[la - i - STEP..la - i] == b[lb - i - STEP..lb - i] {
        i += STEP;
    }
    let rest = a[..la - i].iter().rev().zip(b[..lb - i].iter().rev());
    i + rest.take(n - i).take_while(|(x, y)| x == y).count()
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

    #[test]
    fn long_texts_give_the_same_span_as_a_byte_scan() {
        let base = "ab\u{301}c".repeat(300);
        for at in [0, 1, 63, 64, 65, 500, base.len() - 1, base.len()] {
            let at = (0..=at).rev().find(|i| base.is_char_boundary(*i)).unwrap_or(0);
            let mut new = base.clone();
            new.insert(at, 'x');
            let span = text_span(&base, &new).unwrap();
            assert!(span.start <= at && at < span.end, "{at}: {span:?}");
            assert_eq!(&new[..span.start], &base[..span.start]);
            assert_eq!(&new[span.end..], &base[base.len() - (new.len() - span.end)..]);
        }
    }
}
