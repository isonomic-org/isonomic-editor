// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading a block's rich text from canonical JSON in one pass.

use std::collections::BTreeMap;

use editor_model::{ATOM_CHAR, Atom, InlineText, Mark, MarkKind, Marks, Run};
use serde_json::Value;

use crate::json::props_from;

/// A mark entry that fits the text: its range and the mark.
struct Entry {
    start: usize,
    end: usize,
    mark: Mark,
}

/// Rich text from a `content` object. Entries are read as if applied
/// one by one in input order (atoms first, then marks), so a later
/// entry wins over an earlier one of the same kind; one that does not
/// fit the text is skipped. The runs are built in one sweep over the
/// sorted ends of the entries, so reading costs about the entries
/// times their logarithm, not the entries times the text.
pub(crate) fn inline_from(value: &Value) -> InlineText {
    inline_within(value, usize::MAX)
}

/// As [`inline_from`], with every atom attribute nested deeper than
/// `depth` left out; the atom stays.
pub(crate) fn inline_within(value: &Value, depth: usize) -> InlineText {
    let text = value.get("text").and_then(Value::as_str).unwrap_or_default();
    let mut atoms: BTreeMap<usize, Atom> = BTreeMap::new();
    for atom in value.get("atoms").and_then(Value::as_array).into_iter().flatten() {
        let at = atom.get("at").and_then(Value::as_u64).unwrap_or(u64::MAX) as usize;
        let kind = atom.get("kind").and_then(Value::as_str).unwrap_or_default();
        let end = at.saturating_add(ATOM_CHAR.len_utf8());
        if kind.is_empty() || !text.get(at..end).is_some_and(|here| here.starts_with(ATOM_CHAR)) {
            continue;
        }
        let mut attrs = props_from(atom.get("attrs"));
        attrs.retain(|_, value| value.depth() <= depth);
        atoms.insert(at, Atom { kind: kind.to_owned(), attrs });
    }
    let mut entries = Vec::new();
    for mark in value.get("marks").and_then(Value::as_array).into_iter().flatten() {
        let number = |key: &str| mark.get(key).and_then(Value::as_u64).map(|n| n as usize);
        let kind = mark.get("type").and_then(Value::as_str).and_then(MarkKind::from_key);
        let (Some(start), Some(end), Some(kind)) = (number("start"), number("end"), kind) else {
            continue;
        };
        let value = mark.get("value").and_then(Value::as_str);
        let fits = start < end
            && end <= text.len()
            && text.is_char_boundary(start)
            && text.is_char_boundary(end);
        if (kind.has_value() && value.is_none()) || !fits {
            continue;
        }
        entries.push(Entry { start, end, mark: Mark::new(kind, value) });
    }
    build(text, atoms, &entries)
}

/// Runs for `text`: a cut wherever an atom or an entry starts or ends,
/// and for each stretch between two cuts the marks of the entries over
/// it, the latest entry of each kind winning.
fn build(text: &str, mut atoms: BTreeMap<usize, Atom>, entries: &[Entry]) -> InlineText {
    let mut starts: Vec<(usize, usize)> =
        entries.iter().enumerate().map(|(order, e)| (e.start, order)).collect();
    let mut ends: Vec<(usize, usize)> =
        entries.iter().enumerate().map(|(order, e)| (e.end, order)).collect();
    starts.sort_unstable();
    ends.sort_unstable();
    let mut cuts: Vec<usize> = vec![0, text.len()];
    cuts.extend(starts.iter().chain(&ends).map(|(at, _)| *at));
    for at in atoms.keys() {
        cuts.extend([*at, at + ATOM_CHAR.len_utf8()]);
    }
    cuts.sort_unstable();
    cuts.dedup();
    // Per kind, the entries covering the current stretch by input
    // order: the last one is the mark it takes.
    let mut active: Vec<BTreeMap<usize, &Mark>> = vec![BTreeMap::new(); MarkKind::ALL.len()];
    let slot = |mark: &Mark| MarkKind::ALL.iter().position(|kind| *kind == mark.kind());
    let (mut next_start, mut next_end) = (0, 0);
    let mut runs = Vec::new();
    for pair in cuts.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        while next_end < ends.len() && ends[next_end].0 <= from {
            let mark = &entries[ends[next_end].1].mark;
            if let Some(slot) = slot(mark) {
                active[slot].remove(&ends[next_end].1);
            }
            next_end += 1;
        }
        while next_start < starts.len() && starts[next_start].0 <= from {
            let order = starts[next_start].1;
            let mark = &entries[order].mark;
            if let Some(slot) = slot(mark) {
                active[slot].insert(order, mark);
            }
            next_start += 1;
        }
        let mut marks = Marks::default();
        for held in &active {
            if let Some((_, mark)) = held.last_key_value() {
                marks.set(mark);
            }
        }
        runs.push(Run { len: to - from, marks, atom: atoms.remove(&from) });
    }
    // The runs cover the text, end on character boundaries and put
    // each atom on its placeholder, so this does not fail.
    InlineText::from_runs(text.to_owned(), runs).unwrap_or_else(|_| InlineText::plain(text))
}

#[cfg(test)]
mod tests {
    use editor_model::{ATOM_CHAR, Atom, InlineText, Mark, MarkKind, Marks};
    use serde_json::{Value, json};

    use super::inline_from;

    /// Reading as before: each entry applied to the whole text in turn.
    fn one_by_one(value: &Value) -> InlineText {
        let text = value["text"].as_str().unwrap_or_default();
        let mut inline = InlineText::plain(text);
        for atom in value["atoms"].as_array().into_iter().flatten() {
            let at = atom["at"].as_u64().unwrap_or(u64::MAX) as usize;
            let kind = atom["kind"].as_str().unwrap_or_default();
            let end = at.saturating_add(ATOM_CHAR.len_utf8());
            if kind.is_empty() || text.get(at..end) != Some(ATOM_CHAR.to_string().as_str()) {
                continue;
            }
            let atom = Atom { kind: kind.to_owned(), attrs: Default::default() };
            let _ = inline.replace(at..end, &InlineText::atom(atom, Marks::default()));
        }
        for mark in value["marks"].as_array().into_iter().flatten() {
            let number = |key: &str| mark[key].as_u64().map(|n| n as usize);
            let kind = mark["type"].as_str().and_then(MarkKind::from_key);
            let (Some(start), Some(end), Some(kind)) = (number("start"), number("end"), kind)
            else {
                continue;
            };
            let value = mark["value"].as_str();
            if kind.has_value() && value.is_none() {
                continue;
            }
            let _ = inline.add_mark(start..end, &Mark::new(kind, value));
        }
        inline
    }

    /// A fixed-seed generator, so the test is the same on every run.
    struct Seeded(u64);

    impl Seeded {
        fn below(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % n as u64) as usize
        }
    }

    #[test]
    fn reads_as_applying_each_entry_in_turn() {
        let mut rng = Seeded(0x0049_5eed);
        let pieces = ["a", "\u{e9}", "\u{FFFC}", "\u{1F600}", " "];
        let types = ["bold", "italic", "code", "link", "highlight", "color", "nope"];
        for case in 0..2000 {
            let text: String =
                (0..rng.below(10)).map(|_| pieces[rng.below(pieces.len())]).collect();
            let len = text.len() + 2;
            let marks: Vec<Value> = (0..rng.below(8))
                .map(|_| {
                    let mut mark = json!({
                        "start": rng.below(len),
                        "end": rng.below(len),
                        "type": types[rng.below(types.len())],
                    });
                    if rng.below(4) > 0 {
                        mark["value"] = json!(["x", "y"][rng.below(2)]);
                    }
                    mark
                })
                .collect();
            let atoms: Vec<Value> = (0..rng.below(4))
                .map(|_| {
                    let kind = ["m", ""][rng.below(3) / 2];
                    json!({ "at": rng.below(len), "kind": kind })
                })
                .collect();
            let value = json!({ "text": text, "marks": marks, "atoms": atoms });
            assert_eq!(inline_from(&value), one_by_one(&value), "case {case}: {value}");
        }
    }
}
