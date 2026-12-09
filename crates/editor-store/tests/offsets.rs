// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Byte offsets over text whose characters are wider than one byte:
//! emoji sequences, combining marks, CJK and inline atoms.

use std::ops::Range;
use std::sync::Arc;

use editor_model::*;
use editor_store::{Store, StoreError};

const FAMILY: &str = "👩‍👩‍👧";
const MIXED: &str = "e\u{301}👩‍👩‍👧漢字🇯🇵a👍🏽한글";

fn registry() -> Arc<Registry> {
    let mut registry = Registry::new();
    registry
        .register(BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any))
        .unwrap();
    registry
        .register(BlockSchema::new(kinds::CODE, ContentKind::Plain, ChildPolicy::None))
        .unwrap();
    Arc::new(registry)
}

fn tx(ops: Vec<Op>) -> Transaction {
    Transaction { ops, selection: None, intent: Intent::Command }
}

fn add(store: &mut Store, kind: &str, text: &str) -> BlockId {
    let id = store.ids().next_id();
    let index = store.snapshot().root().len();
    let block = BlockDraft::new(id, kind).text(InlineText::plain(text));
    store.apply(&tx(vec![Op::InsertBlock { parent: None, index, block }]), None).unwrap();
    id
}

fn replace(id: BlockId, range: Range<usize>, text: &str) -> Op {
    Op::ReplaceText { id, range, with: InlineText::plain(text) }
}

fn inline(store: &Store, id: BlockId) -> InlineText {
    store.snapshot().get(id).unwrap().content.to_inline()
}

fn text(store: &Store, id: BlockId) -> String {
    inline(store, id).text().to_owned()
}

/// Every grapheme boundary of `text`, both ends included.
fn boundaries(text: &str) -> Vec<usize> {
    let mut out = vec![0];
    while *out.last().unwrap() < text.len() {
        out.push(next_grapheme(text, *out.last().unwrap()));
    }
    out
}

/// The snapshot must equal what a fresh replica reads from the bytes.
fn assert_matches_bytes(store: &Store) {
    let reopened = Store::open(registry(), 99, &store.export_snapshot().unwrap()).unwrap();
    let (a, b) = (store.snapshot(), reopened.snapshot());
    assert_eq!(a.flat(), b.flat());
    for id in a.flat() {
        assert_eq!(a.get(id), b.get(id), "block {id}");
    }
}

fn sync(a: &mut Store, b: &mut Store) {
    let (to_b, to_a) =
        (a.export_since(&b.version()).unwrap(), b.export_since(&a.version()).unwrap());
    b.import(&to_b).unwrap();
    a.import(&to_a).unwrap();
}

fn mention(user: &str) -> Atom {
    Atom { kind: "mention".into(), attrs: Props::from([("user".into(), user.into())]) }
}

/// Applies one text operation to the store and to a model value kept
/// beside it, then requires the two to agree.
fn step(store: &mut Store, oracle: &mut InlineText, op: Op) {
    match &op {
        Op::ReplaceText { range, with, .. } => oracle.replace(range.clone(), with).unwrap(),
        Op::AddMark { range, mark, .. } => oracle.add_mark(range.clone(), mark).unwrap(),
        Op::RemoveMark { range, kind, .. } => oracle.remove_mark(range.clone(), *kind).unwrap(),
        _ => unreachable!(),
    }
    let id = op.target();
    let shown = format!("{op:?}");
    store.apply(&tx(vec![op]), None).unwrap();
    assert_eq!(&inline(store, id), oracle, "after {shown}");
}

#[test]
fn inserting_and_deleting_at_every_grapheme_boundary() {
    let cuts = boundaries(MIXED);
    assert_eq!(cuts.len(), 10, "nine graphemes");
    for insert in ["x", "é", "字", FAMILY, "e\u{301}"] {
        for &at in &cuts {
            let mut store = Store::new(registry(), 1);
            let a = add(&mut store, kinds::PARAGRAPH, MIXED);
            store.apply(&tx(vec![replace(a, at..at, insert)]), None).unwrap();
            let mut want = MIXED.to_owned();
            want.insert_str(at, insert);
            assert_eq!(text(&store, a), want);
            assert!(store.undo().is_some());
            assert_eq!(text(&store, a), MIXED);
        }
    }
    for pair in cuts.windows(2) {
        let mut store = Store::new(registry(), 1);
        let a = add(&mut store, kinds::PARAGRAPH, MIXED);
        store.apply(&tx(vec![replace(a, pair[0]..pair[1], "")]), None).unwrap();
        let mut want = MIXED.to_owned();
        want.replace_range(pair[0]..pair[1], "");
        assert_eq!(text(&store, a), want);
        assert_matches_bytes(&store);
    }
}

#[test]
fn marks_cover_exactly_the_bytes_asked_for() {
    let cuts = boundaries(MIXED);
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, kinds::PARAGRAPH, MIXED);
    let mut oracle = InlineText::plain(MIXED);
    let link = Mark::Link("https://example.org/é".into());
    for (i, &start) in cuts.iter().enumerate() {
        for &end in &cuts[i + 1..] {
            step(
                &mut store,
                &mut oracle,
                Op::AddMark { id: a, range: start..end, mark: Mark::Bold },
            );
            step(
                &mut store,
                &mut oracle,
                Op::AddMark { id: a, range: start..end, mark: link.clone() },
            );
            assert!(inline(&store, a).range_has(start..end, MarkKind::Bold));
            // Take the marks off again, an inner part first when there is one.
            let inner = cuts[i + 1]..end;
            for kind in [MarkKind::Bold, MarkKind::Link] {
                step(&mut store, &mut oracle, Op::RemoveMark { id: a, range: inner.clone(), kind });
                step(&mut store, &mut oracle, Op::RemoveMark { id: a, range: start..end, kind });
            }
            assert_eq!(inline(&store, a), InlineText::plain(MIXED));
        }
    }
    assert_matches_bytes(&store);
}

#[test]
fn typing_inside_marked_wide_text_keeps_the_marks_given() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, kinds::PARAGRAPH, "漢字👍🏽한글");
    let mut oracle = InlineText::plain("漢字👍🏽한글");
    let len = oracle.len();
    step(&mut store, &mut oracle, Op::AddMark { id: a, range: 3..len - 3, mark: Mark::Bold });
    step(&mut store, &mut oracle, Op::AddMark { id: a, range: 6..len, mark: Mark::Code });
    // Plain text in the middle of the bold run, at its edges and at both ends.
    for nth in [2, 1, 5, 0] {
        let at = boundaries(oracle.text())[nth];
        step(&mut store, &mut oracle, replace(a, at..at, "é字"));
    }
    let end = oracle.len();
    step(&mut store, &mut oracle, replace(a, end..end, FAMILY));
    // Styled text into plain text, and over a marked selection.
    let styled = InlineText::styled("🇯🇵", Marks::default().with(Mark::Italic));
    step(&mut store, &mut oracle, Op::ReplaceText { id: a, range: 0..0, with: styled.clone() });
    let cuts = boundaries(oracle.text());
    let range = cuts[2]..cuts[6];
    step(&mut store, &mut oracle, Op::ReplaceText { id: a, range, with: styled });
    assert_matches_bytes(&store);
}

#[test]
fn atoms_between_wide_characters_stay_one_run_each() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, kinds::PARAGRAPH, "👍🏽漢");
    let mut oracle = InlineText::plain("👍🏽漢");
    let cut = "👍🏽".len();
    let atom = |user: &str| InlineText::atom(mention(user), Marks::default());
    step(&mut store, &mut oracle, Op::ReplaceText { id: a, range: cut..cut, with: atom("é") });
    // The same atom twice, side by side, then a different one.
    step(&mut store, &mut oracle, Op::ReplaceText { id: a, range: cut..cut, with: atom("é") });
    step(&mut store, &mut oracle, Op::ReplaceText { id: a, range: 0..0, with: atom("u2") });
    assert_eq!(inline(&store, a).runs().iter().filter(|run| run.atom.is_some()).count(), 3);
    // Text typed against an atom on either side is not part of it.
    let first = ATOM_CHAR.len_utf8();
    step(&mut store, &mut oracle, replace(a, first..first, "字"));
    step(&mut store, &mut oracle, replace(a, 0..0, "é"));
    let between = oracle.text().find(ATOM_CHAR).unwrap() + first + "字👍🏽".len() + first;
    step(&mut store, &mut oracle, replace(a, between..between, "x"));
    // A bare placeholder character is text, not an atom.
    let end = oracle.len();
    step(&mut store, &mut oracle, replace(a, end..end, "\u{FFFC}"));
    // Marks pass over atoms and come off again.
    let len = oracle.len();
    step(&mut store, &mut oracle, Op::AddMark { id: a, range: 0..len, mark: Mark::Bold });
    step(
        &mut store,
        &mut oracle,
        Op::RemoveMark { id: a, range: 2..len - 3, kind: MarkKind::Bold },
    );
    // Deleting an atom takes it alone.
    let at = oracle.text().find(ATOM_CHAR).unwrap();
    step(&mut store, &mut oracle, replace(a, at..at + first, ""));
    assert_matches_bytes(&store);
    while store.undo().is_some() {}
    assert!(store.snapshot().is_empty());
}

#[test]
fn offsets_inside_a_character_are_refused_and_change_nothing() {
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, kinds::PARAGRAPH, MIXED);
    let code = add(&mut store, kinds::CODE, MIXED);
    let len = MIXED.len();
    let bad = |result: Result<Changes, StoreError>| {
        matches!(result, Err(StoreError::Model(ModelError::BadRange)))
    };
    let ranges = [2..2, 0..2, 2..3, 4..len, 5..6, len - 1..len, len..len + 1, len + 1..len + 1];
    for id in [a, code] {
        for range in ranges.clone() {
            let op = replace(id, range.clone(), "x");
            assert!(bad(store.apply(&tx(vec![op]), None)), "{range:?}");
        }
        #[allow(clippy::reversed_empty_ranges)]
        let op = replace(id, 3..1, "x");
        assert!(bad(store.apply(&tx(vec![op]), None)));
    }
    for range in ranges {
        let add = Op::AddMark { id: a, range: range.clone(), mark: Mark::Bold };
        assert!(bad(store.apply(&tx(vec![add]), None)), "{range:?}");
        let remove = Op::RemoveMark { id: a, range: range.clone(), kind: MarkKind::Bold };
        assert!(bad(store.apply(&tx(vec![remove]), None)), "{range:?}");
    }
    // A good operation before a bad one is rolled back with it.
    let both = tx(vec![replace(a, 0..0, "字"), replace(a, 1..1, "x")]);
    assert!(bad(store.apply(&both, None)));
    assert_eq!(text(&store, a), MIXED);
    assert_eq!(text(&store, code), MIXED);
    assert!(!store.can_redo());
    assert!(store.anchor(Position::new(a, 2)).is_none());
    assert!(store.anchor(Position::new(a, len + 1)).is_none());
    // The store still works afterwards.
    store.apply(&tx(vec![replace(a, len..len, "!")]), None).unwrap();
    assert_matches_bytes(&store);
    // The refused transactions left no undo steps behind.
    assert!(store.undo().is_some());
    assert_eq!(text(&store, a), MIXED);
    assert!(store.undo().is_some());
    assert_eq!(store.snapshot().root(), [a]);
}

#[test]
fn anchors_count_bytes_not_characters() {
    let mut one = Store::new(registry(), 1);
    let a = add(&mut one, kinds::PARAGRAPH, MIXED);
    let cuts = boundaries(MIXED);
    let anchors: Vec<_> =
        cuts.iter().map(|&at| one.anchor(Position::new(a, at)).unwrap()).collect();
    for (anchor, &at) in anchors.iter().zip(&cuts) {
        assert_eq!(one.resolve(anchor).unwrap().offset, at);
    }
    let mut two = Store::open(registry(), 2, &one.export_snapshot().unwrap()).unwrap();
    // A remote insert before the third grapheme, a local delete of the fifth.
    two.apply(&tx(vec![replace(a, cuts[2]..cuts[2], FAMILY)]), None).unwrap();
    one.apply(&tx(vec![replace(a, cuts[4]..cuts[5], "")]), None).unwrap();
    sync(&mut one, &mut two);
    assert_eq!(text(&one, a), text(&two, a));
    let gone = cuts[5] - cuts[4];
    for (index, anchor) in anchors.iter().enumerate() {
        let want = match index {
            0..=1 => cuts[index],
            2..=4 => cuts[index] + FAMILY.len(),
            _ => cuts[index] + FAMILY.len() - gone,
        };
        let at = one.resolve(anchor).unwrap().offset;
        // An anchor at the insertion point may stay on either side of it.
        if index == 2 {
            assert!(at == cuts[2] || at == want, "{at}");
        } else {
            assert_eq!(at, want, "anchor {index}");
        }
        assert!(inline(&one, a).is_boundary(at));
    }
}

#[test]
fn peers_agree_on_wide_text_edited_at_once() {
    let mut one = Store::new(registry(), 1);
    let a = add(&mut one, kinds::PARAGRAPH, MIXED);
    let mut two = Store::open(registry(), 2, &one.export_snapshot().unwrap()).unwrap();
    let mut three = Store::open(registry(), 3, &one.export_snapshot().unwrap()).unwrap();
    let cuts = boundaries(MIXED);
    let len = MIXED.len();
    one.apply(
        &tx(vec![
            replace(a, cuts[1]..cuts[1], "🇯🇵"),
            Op::AddMark { id: a, range: 0..cuts[4] + "🇯🇵".len(), mark: Mark::Bold },
        ]),
        None,
    )
    .unwrap();
    two.apply(
        &tx(vec![
            replace(a, cuts[1]..cuts[2], "字"),
            Op::AddMark { id: a, range: 0..3, mark: Mark::Link("https://example.org".into()) },
            Op::ReplaceText {
                id: a,
                range: 3..3,
                with: InlineText::atom(mention("u1"), Marks::default()),
            },
        ]),
        None,
    )
    .unwrap();
    three
        .apply(
            &tx(vec![
                Op::AddMark { id: a, range: cuts[2]..len, mark: Mark::Bold },
                Op::RemoveMark { id: a, range: cuts[3]..cuts[8], kind: MarkKind::Bold },
                replace(a, len..len, "한"),
                replace(a, 0..0, "e\u{301}"),
            ]),
            None,
        )
        .unwrap();
    sync(&mut one, &mut two);
    sync(&mut two, &mut three);
    sync(&mut one, &mut three);
    sync(&mut one, &mut two);
    let merged = inline(&one, a);
    assert_eq!(inline(&two, a), merged);
    assert_eq!(inline(&three, a), merged);
    assert!(merged.text().starts_with("e\u{301}") && merged.text().ends_with("한"));
    assert!(merged.text().contains("🇯🇵") && merged.text().contains('字'));
    assert_eq!(merged.runs().iter().filter(|run| run.atom.is_some()).count(), 1);
    for store in [&one, &two, &three] {
        assert_matches_bytes(store);
    }
    // Each peer can still edit at the end of what it sees.
    let end = merged.len();
    two.apply(&tx(vec![replace(a, end..end, "👍🏽")]), None).unwrap();
    sync(&mut one, &mut two);
    assert_eq!(text(&one, a), format!("{}👍🏽", merged.text()));
}

#[test]
fn code_blocks_take_wide_text_and_drop_atoms() {
    let mut store = Store::new(registry(), 1);
    let code = add(&mut store, kinds::CODE, "字é");
    let pasted = {
        let mut text = InlineText::styled("👍🏽", Marks::default().with(Mark::Bold));
        text.append(&InlineText::atom(mention("u1"), Marks::default()));
        text.append(&InlineText::plain("한\u{FFFC}"));
        text
    };
    store
        .apply(&tx(vec![Op::ReplaceText { id: code, range: 3..3, with: pasted.clone() }]), None)
        .unwrap();
    assert_eq!(store.snapshot().get(code).unwrap().content, Content::Plain("字👍🏽한é".into()));
    assert_matches_bytes(&store);
    store.apply(&tx(vec![replace(code, 3..11, "")]), None).unwrap();
    assert_eq!(text(&store, code), "字한é");

    // A paragraph with marks and an atom, turned into code and back.
    let para = add(&mut store, kinds::PARAGRAPH, "漢");
    store.apply(&tx(vec![Op::ReplaceText { id: para, range: 3..3, with: pasted }]), None).unwrap();
    let to = |kind: &str| Op::SetKind { id: para, kind: BlockKind::new(kind) };
    store.apply(&tx(vec![to(kinds::CODE)]), None).unwrap();
    assert_eq!(store.snapshot().get(para).unwrap().content, Content::Plain("漢👍🏽한".into()));
    assert_matches_bytes(&store);
    store.apply(&tx(vec![to(kinds::PARAGRAPH), replace(para, 3..3, "é")]), None).unwrap();
    assert_eq!(inline(&store, para), InlineText::plain("漢é👍🏽한"));
    assert_matches_bytes(&store);
    assert!(store.undo().is_some() && store.undo().is_some());
    let back = inline(&store, para);
    assert_eq!(back.text(), "漢👍🏽\u{FFFC}한\u{FFFC}");
    assert!(back.range_has(3..11, MarkKind::Bold) && !back.range_has(0..3, MarkKind::Bold));
    assert_eq!(back.runs().iter().filter(|run| run.atom.is_some()).count(), 1);
    assert_matches_bytes(&store);
}

#[test]
fn long_wide_text_is_edited_and_marked_near_its_end() {
    let long = "漢👍🏽é".repeat(4_000);
    let mut store = Store::new(registry(), 1);
    let a = add(&mut store, kinds::PARAGRAPH, &long);
    let mut oracle = InlineText::plain(&long);
    let len = long.len();
    let unit = "漢👍🏽é".len();
    step(
        &mut store,
        &mut oracle,
        Op::AddMark { id: a, range: len - 3 * unit..len - 2, mark: Mark::Bold },
    );
    step(&mut store, &mut oracle, replace(a, len - unit..len - unit, "한"));
    step(
        &mut store,
        &mut oracle,
        Op::RemoveMark { id: a, range: len - 2 * unit..len + 3, kind: MarkKind::Bold },
    );
    step(&mut store, &mut oracle, replace(a, 3..len - 2 * unit, ""));
    assert_eq!(text(&store, a), "漢漢👍🏽é한漢👍🏽é");
    assert_matches_bytes(&store);
}

/// A fixed sequence of numbers, so the walk below is the same on every run.
struct Seq(u64);

impl Seq {
    fn below(&mut self, bound: usize) -> usize {
        self.0 =
            self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % bound
    }
}

#[test]
fn a_long_walk_of_edits_matches_the_model() {
    let pieces = ["a", "é", "e\u{301}", "漢字", FAMILY, "🇯🇵", "👍🏽", " ", "한"];
    let marks = [
        Mark::Bold,
        Mark::Italic,
        Mark::Code,
        Mark::Link("https://example.org/a".into()),
        Mark::Link("https://example.org/b".into()),
        Mark::Color("red".into()),
    ];
    for seed in 1..=4 {
        let mut seq = Seq(seed);
        let mut store = Store::new(registry(), 1);
        let a = add(&mut store, kinds::PARAGRAPH, MIXED);
        let mut oracle = InlineText::plain(MIXED);
        for _ in 0..150 {
            let cuts = boundaries(oracle.text());
            let start = cuts[seq.below(cuts.len())];
            let later: Vec<usize> = cuts.iter().copied().filter(|cut| *cut >= start).collect();
            let end = later[seq.below(later.len().min(4))];
            let op = match seq.below(8) {
                0..=2 => {
                    let mut set = Marks::default();
                    if seq.below(3) == 0 {
                        set.set(&marks[seq.below(marks.len())]);
                    }
                    let with = InlineText::styled(pieces[seq.below(pieces.len())], set);
                    Op::ReplaceText { id: a, range: start..start, with }
                }
                3 => Op::ReplaceText { id: a, range: start..end, with: InlineText::new() },
                4 => {
                    let with = InlineText::atom(mention("u"), Marks::default());
                    Op::ReplaceText { id: a, range: start..end, with }
                }
                5..=6 => Op::AddMark {
                    id: a,
                    range: start..end,
                    mark: marks[seq.below(marks.len())].clone(),
                },
                _ => {
                    let kind = marks[seq.below(marks.len())].kind();
                    Op::RemoveMark { id: a, range: start..end, kind }
                }
            };
            step(&mut store, &mut oracle, op);
        }
        assert_matches_bytes(&store);
        let mut peer = Store::open(registry(), 2, &store.export_snapshot().unwrap()).unwrap();
        while store.undo().is_some() {}
        assert!(store.snapshot().is_empty());
        sync(&mut store, &mut peer);
        assert!(peer.snapshot().is_empty());
    }
}
