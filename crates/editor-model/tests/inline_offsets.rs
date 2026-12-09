// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Offsets into rich text whose characters are wider than one byte.

use editor_model::*;

const FAMILY: &str = "👩‍👩‍👧";

fn bold() -> Marks {
    Marks::default().with(Mark::Bold)
}

fn run(len: usize, marks: Marks) -> Run {
    Run { len, marks, atom: None }
}

fn mention() -> Atom {
    Atom { kind: "mention".into(), attrs: Props::new() }
}

#[test]
fn grapheme_steps_from_any_byte() {
    let text = format!("e\u{301}{FAMILY}🇯🇵🇰🇷한");
    let mut cuts = vec![0];
    while *cuts.last().unwrap() < text.len() {
        cuts.push(next_grapheme(&text, *cuts.last().unwrap()));
    }
    assert_eq!(cuts, [0, 3, 21, 29, 37, 40]);
    let inline = InlineText::plain(&text);
    for at in 0..=text.len() + 3 {
        assert_eq!(inline.is_boundary(at), cuts.contains(&at), "is_boundary({at})");
        // Stepping from anywhere, a byte inside a character included,
        // lands on a boundary on the right side.
        let (prev, next) = (prev_grapheme(&text, at), next_grapheme(&text, at));
        assert!(cuts.contains(&prev) && cuts.contains(&next), "from {at}: {prev}, {next}");
        assert!(prev < at.max(1) && (next > at || next == text.len()), "from {at}: {prev}, {next}");
        if cuts.contains(&at) {
            let index = cuts.iter().position(|cut| *cut == at).unwrap();
            assert_eq!(prev, cuts[index.saturating_sub(1)]);
            assert_eq!(next, cuts[(index + 1).min(cuts.len() - 1)]);
        }
    }
    assert_eq!((prev_grapheme("", 0), next_grapheme("", 0), next_grapheme("", 9)), (0, 0, 0));
    assert!(InlineText::new().is_boundary(0) && !InlineText::new().is_boundary(1));
}

#[test]
fn word_steps_over_wide_text_from_any_byte() {
    let text = "héllo 漢字 wörld👍🏽 e\u{301}nd";
    for at in 0..=text.len() + 3 {
        let (prev, next, word) = (prev_word(text, at), next_word(text, at), word_range(text, at));
        for edge in [prev, next, word.start, word.end] {
            assert!(text.is_char_boundary(edge), "from {at}: {edge}");
        }
        assert!(prev <= at && (next > at || next == text.len()));
        assert!(word.start <= word.end && word.start <= at.min(text.len()));
    }
    assert_eq!(word_range(text, 2), 0..6, "inside é");
    assert_eq!(next_word(text, 0), 6);
    assert_eq!(prev_word(text, text.len()), text.len() - "e\u{301}nd".len());
    assert_eq!(word_range(text, text.len()), text.len() - 5..text.len());
}

#[test]
fn slices_clamp_to_characters_and_keep_runs() {
    let mut text = InlineText::styled("漢字", bold());
    text.append(&InlineText::atom(mention(), Marks::default()));
    text.append(&InlineText::plain("👍🏽é"));
    let len = text.len();
    assert_eq!(text.slice(0..len), text);
    assert_eq!(text.slice(0..usize::MAX), text);
    // Ends inside a character fall back to its start.
    assert_eq!(text.slice(1..5), InlineText::styled("漢", bold()));
    assert_eq!(text.slice(4..5), InlineText::new());
    assert_eq!(text.slice(3..len - 1).text(), "字\u{FFFC}👍🏽");
    #[allow(clippy::reversed_empty_ranges)]
    let reversed = text.slice(9..3);
    assert_eq!(reversed, InlineText::new());
    assert_eq!(text.slice(len..len + 5), InlineText::new());
    assert_eq!(text.slice(usize::MAX..usize::MAX), InlineText::new());
    // The atom comes out whole, as its own run, with its neighbours' marks.
    let middle = text.slice(3..13);
    assert_eq!(middle.runs().len(), 3);
    assert!(middle.runs()[0].marks.bold && middle.runs()[1].atom.is_some());
    // Every pair of byte offsets yields runs that cover the slice exactly.
    for start in 0..=len + 1 {
        for end in 0..=len + 1 {
            let part = text.slice(start..end);
            assert_eq!(part.runs().iter().map(|run| run.len).sum::<usize>(), part.len());
            assert!(InlineText::from_runs(part.text().to_owned(), part.runs().to_vec()).is_ok());
        }
    }
}

#[test]
fn edits_off_a_character_are_refused_and_leave_the_text_alone() {
    let mut text = InlineText::styled("漢é", bold());
    text.append(&InlineText::plain(FAMILY));
    let before = text.clone();
    let len = text.len();
    #[allow(clippy::reversed_empty_ranges)]
    let ranges = [1..1, 0..2, 4..5, 3..4, len - 1..len, len..len + 1, len + 1..len + 1, 3..0];
    for range in ranges {
        assert_eq!(text.replace(range.clone(), &InlineText::plain("x")), Err(ModelError::BadRange));
        assert_eq!(text.add_mark(range.clone(), &Mark::Italic), Err(ModelError::BadRange));
        assert_eq!(text.remove_mark(range.clone(), MarkKind::Bold), Err(ModelError::BadRange));
        assert!(!text.range_has(range.clone(), MarkKind::Bold) || range.start < range.end);
        assert_eq!(text, before, "{range:?}");
    }
    // Empty ranges on a boundary are accepted and change nothing.
    for at in [0, 3, 5, len] {
        text.add_mark(at..at, &Mark::Italic).unwrap();
        text.remove_mark(at..at, MarkKind::Bold).unwrap();
        text.replace(at..at, &InlineText::new()).unwrap();
        assert_eq!(text, before);
    }
    // Marks asked about from any byte never panic.
    for at in 0..=len + 2 {
        let _ = text.marks_at(at);
    }
    assert!(text.marks_at(4).bold, "inside é");
    assert!(text.marks_at(5).bold && text.marks_at(6).is_plain());
}

#[test]
fn runs_must_fit_the_characters() {
    let text = || "漢\u{FFFC}é".to_owned();
    let plain = Marks::default;
    let atom = |len| Run { len, marks: plain(), atom: Some(mention()) };
    assert!(InlineText::from_runs(text(), vec![run(3, bold()), atom(3), run(2, plain())]).is_ok());
    // Runs that end inside a character, fall short or run over.
    for lens in [vec![2, 6], vec![4, 4], vec![3, 3], vec![3, 3, 3], vec![9], vec![]] {
        let runs = lens.into_iter().map(|len| run(len, plain())).collect();
        assert_eq!(InlineText::from_runs(text(), runs), Err(ModelError::BadRuns));
    }
    // An atom covers exactly one placeholder character.
    for runs in [
        vec![atom(3), run(5, plain())],
        vec![run(3, plain()), atom(5)],
        vec![run(3, plain()), atom(0), run(5, plain())],
        vec![run(3, plain()), atom(2), run(3, plain())],
    ] {
        assert_eq!(InlineText::from_runs(text(), runs), Err(ModelError::BadRuns));
    }
    let two = "\u{FFFC}\u{FFFC}".to_owned();
    assert_eq!(InlineText::from_runs(two.clone(), vec![atom(6)]), Err(ModelError::BadRuns));
    assert_eq!(InlineText::from_runs(two, vec![atom(3), atom(3)]).unwrap().runs().len(), 2);
    // Empty runs are dropped and equal neighbours joined.
    let runs =
        vec![run(0, bold()), run(3, plain()), run(0, bold()), run(5, plain()), run(0, bold())];
    assert_eq!(InlineText::from_runs(text(), runs).unwrap(), InlineText::plain(&text()));
    assert_eq!(
        InlineText::from_runs(String::new(), vec![run(0, bold())]).unwrap(),
        InlineText::new()
    );
}

#[test]
#[ignore = "issue #57"]
fn a_run_longer_than_any_text_is_refused() {
    let run = |len, marks| Run { len, marks, atom: None };
    let bold = Marks::default().with(Mark::Bold);
    let runs = vec![run(1, Marks::default()), run(usize::MAX, bold), run(2, Marks::default())];
    assert_eq!(InlineText::from_runs("ab".into(), runs), Err(ModelError::BadRuns));
}
