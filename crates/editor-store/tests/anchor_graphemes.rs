// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An anchor resolves to a grapheme boundary even when a remote edit
//! joins the text around it into one grapheme: it moves back to the
//! start of that grapheme. Held anchors and decoded bytes alike.

mod common;

use common::*;
use editor_model::*;
use editor_store::Store;

/// A join: the starting text, the anchor's offset in it, text the
/// anchor's replica types meanwhile (offset and text), and the range
/// the other replica removes. Once merged, the text around the anchor
/// is one grapheme.
struct Join {
    text: &'static str,
    at: usize,
    typed: Option<(usize, &'static str)>,
    cut: std::ops::Range<usize>,
}

const JOINS: [Join; 4] = [
    // A letter and its accent.
    Join { text: "ab", at: 1, typed: Some((2, "\u{301}")), cut: 1..2 },
    // Two people and the joiner between them.
    Join { text: "\u{1f469}x\u{1f467}", at: 4, typed: Some((5, "\u{200d}")), cut: 4..5 },
    // Two regional indicators, which make a flag.
    Join { text: "\u{1f1e9}x\u{1f1ea}", at: 4, typed: None, cut: 4..5 },
    // A letter and a variation selector after the removed letter.
    Join { text: "\u{2764}ab", at: 3, typed: Some((4, "\u{fe0f}")), cut: 3..4 },
];

fn pair(text: &str) -> (Store, Store, BlockId) {
    let mut one = Store::new(registry(), 1);
    let id = add(&mut one, None, 0, text);
    let mut two = Store::new(registry(), 2);
    sync(&mut one, &mut two);
    (one, two, id)
}

/// Runs the join: `two` types, `one` cuts, and they merge.
fn join(one: &mut Store, two: &mut Store, id: BlockId, join: &Join) {
    if let Some((at, typed)) = join.typed {
        two.apply(&tx(vec![replace(id, at..at, typed)]), None).unwrap();
    }
    one.apply(&tx(vec![replace(id, join.cut.clone(), "")]), None).unwrap();
    sync(one, two);
}

fn assert_on_boundary(store: &Store, at: Position) {
    let doc = store.snapshot();
    let text = doc.get(at.block).unwrap().content.text();
    assert!(is_grapheme_boundary(text, at.offset), "{at:?} in {text:?}");
}

#[test]
fn a_held_anchor_moves_to_the_start_of_a_joined_grapheme() {
    for case in &JOINS {
        let (mut one, mut two, id) = pair(case.text);
        let anchor = two.anchor(Position::new(id, case.at)).unwrap();
        join(&mut one, &mut two, id, case);
        let now = text(&two, id);
        assert!(!is_grapheme_boundary(&now, case.cut.start), "{now:?} did not join");
        let resolved = two.resolve(&anchor).unwrap();
        assert_on_boundary(&two, resolved);
        let start = prev_grapheme(&now, case.cut.start);
        assert_eq!(resolved, Position::new(id, start), "{:?} -> {now:?}", case.text);
    }
}

#[test]
fn the_issue_case_resolves_before_the_letter() {
    let (mut one, mut two, id) = pair("ab");
    let anchor = two.anchor(Position::new(id, 1)).unwrap();
    join(&mut one, &mut two, id, &JOINS[0]);
    assert_eq!(text(&two, id), "a\u{301}");
    assert_eq!(two.resolve(&anchor), Some(Position::new(id, 0)));
}

#[test]
fn a_decoded_anchor_moves_to_the_start_of_a_joined_grapheme() {
    for case in &JOINS {
        let (mut one, mut two, id) = pair(case.text);
        let bytes = one.anchor(Position::new(id, case.at)).unwrap().encode();
        // Decoded before the edit and resolved after it.
        let early = two.decode_anchor(&bytes).unwrap();
        join(&mut one, &mut two, id, case);
        let early = two.resolve(&early).unwrap();
        assert_on_boundary(&two, early);
        // Decoded after the edit, where the marker is inside a grapheme.
        for store in [&one, &two] {
            let late = store.decode_anchor(&bytes).expect("decoded inside a grapheme");
            let late = store.resolve(&late).unwrap();
            assert_eq!(early, late, "{:?}", case.text);
            // It encodes again and decodes to the same place.
            let again = store.decode_anchor(&store.anchor(late).unwrap().encode()).unwrap();
            assert_eq!(store.resolve(&again), Some(late));
        }
    }
}

#[test]
fn an_anchor_moves_back_when_an_accent_is_typed_after_it() {
    let (mut one, mut two, id) = pair("ab");
    let anchor = two.anchor(Position::new(id, 1)).unwrap();
    one.apply(&tx(vec![replace(id, 1..1, "\u{301}")]), None).unwrap();
    sync(&mut one, &mut two);
    let at = two.resolve(&anchor).unwrap();
    assert_on_boundary(&two, at);
}

#[test]
fn an_anchor_that_follows_a_split_with_an_accent_before_it_lands_on_a_boundary() {
    let (mut one, mut two, id) = pair("one t\u{301}wo!");
    let anchor = two.anchor(Position::new(id, 8)).unwrap();
    let new = one.ids().next_id();
    let ops = vec![
        replace(id, 3..10, ""),
        Op::InsertBlock { parent: None, index: 1, block: para(new, " t\u{301}wo!") },
    ];
    one.apply(&tx(ops), None).unwrap();
    sync(&mut one, &mut two);
    let at = two.resolve(&anchor).unwrap();
    assert_eq!(at, Position::new(new, 5));
    assert_on_boundary(&two, at);
}

/// A fixed-seed generator, so the run is the same every time.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() as usize) % n.max(1)
    }
}

/// Pieces that join with their neighbours in many ways.
const PIECES: [&str; 9] =
    ["a", "b", "\u{301}", "\u{200d}", "\u{1f469}", "\u{1f1e9}", "\u{1f1ea}", "\u{fe0f}", " "];

fn boundaries(text: &str) -> Vec<usize> {
    (0..=text.len()).filter(|at| is_grapheme_boundary(text, *at)).collect()
}

/// A random edit at grapheme boundaries of the store's text.
fn edit(rng: &mut Lcg, store: &mut Store, id: BlockId) {
    let now = text(store, id);
    let marks = boundaries(&now);
    let start = marks[rng.below(marks.len())];
    let after: Vec<usize> = marks.iter().copied().filter(|at| *at >= start).collect();
    let end = if rng.below(2) == 0 { start } else { after[rng.below(after.len().min(3))] };
    let with: String = (0..rng.below(3)).map(|_| PIECES[rng.below(PIECES.len())]).collect();
    if start == end && with.is_empty() {
        return;
    }
    store.apply(&tx(vec![replace(id, start..end, &with)]), None).unwrap();
}

#[test]
fn anchors_stay_on_boundaries_through_random_remote_edits() {
    let mut rng = Lcg(0x167);
    for _ in 0..40 {
        let start: String = (0..8).map(|_| PIECES[rng.below(PIECES.len())]).collect();
        let (mut one, mut two, id) = pair(&start);
        let held: Vec<_> = boundaries(&start)
            .into_iter()
            .map(|at| two.anchor(Position::new(id, at)).unwrap())
            .collect();
        let sent: Vec<_> = held.iter().map(|anchor| anchor.encode()).collect();
        for _ in 0..12 {
            for _ in 0..1 + rng.below(2) {
                edit(&mut rng, &mut one, id);
            }
            if rng.below(3) == 0 {
                edit(&mut rng, &mut two, id);
            }
            sync(&mut one, &mut two);
            for anchor in &held {
                assert_on_boundary(&two, two.resolve(anchor).unwrap());
            }
            for bytes in &sent {
                for store in [&one, &two] {
                    let anchor = store.decode_anchor(bytes).expect("decodes");
                    assert_on_boundary(store, store.resolve(&anchor).unwrap());
                }
            }
        }
    }
}
