// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Block direction from text, and the caret's way through lines that mix
//! directions.

use editor_model::{
    Affinity, Direction, Step, base_direction, has_rtl, is_grapheme_boundary, visual_collapse,
    visual_step,
};

use Affinity::{After, Before};

/// Every caret stop from one edge of the first line to where it leaves it.
fn walk(text: &str, from: (usize, Affinity), right: bool) -> Vec<usize> {
    let (mut at, mut out) = (from, vec![from.0]);
    for _ in 0..=text.len() {
        match visual_step(text, at.0, at.1, right) {
            Some(Step::To(offset, side)) => at = (offset, side),
            _ => return out,
        }
        out.push(at.0);
    }
    panic!("the caret never left {text:?}: {out:?}");
}

#[test]
fn the_first_strong_character_decides() {
    let cases = [
        ("שלום abc", Some(Direction::Rtl)),
        ("abc שלום", Some(Direction::Ltr)),
        ("123 שלום", Some(Direction::Rtl)),
        ("مرحبا", Some(Direction::Rtl)),
        ("\u{FFFC} مرحبا", Some(Direction::Rtl)),
        ("1.\nשלום", Some(Direction::Rtl)),
        ("", None),
        ("😀 123", None),
    ];
    for (text, direction) in cases {
        assert_eq!(base_direction(text), direction, "{text:?}");
    }
    assert!(has_rtl("abc ש") && has_rtl("\u{202E}abc") && !has_rtl("é 漢字 😀"));
}

#[test]
fn text_all_one_way_steps_as_it_is_read() {
    assert_eq!(visual_step("abc", 1, After, true), None, "nothing to reorder");
    // Three letters of two bytes each: Left reads on, Right reads back.
    assert_eq!(walk("אבג", (0, After), false), [0, 2, 4, 6]);
    assert_eq!(walk("אבג", (6, Before), true), [6, 4, 2, 0]);
    assert_eq!(visual_step("אבג", 6, Before, false), Some(Step::Leave(true)));
    assert_eq!(visual_step("אבג", 0, After, true), Some(Step::Leave(false)));
}

#[test]
fn a_mixed_line_is_walked_across_the_screen() {
    // Drawn: a b ב א c. Right goes over each letter once.
    let text = "abאבc";
    assert_eq!(walk(text, (0, After), true), [0, 1, 2, 4, 2, 7]);
    assert_eq!(walk(text, (7, Before), false), [7, 6, 4, 6, 1, 0]);
    // Digits in right-to-left text run left to right. Drawn: ב 1 2 א.
    let text = "א12ב";
    assert_eq!(walk(text, (0, After), false), [0, 2, 3, 2, 6]);
}

#[test]
fn every_grapheme_is_passed_once_and_never_split() {
    let texts = [
        "שָׁלוֹם abc 123",
        "العَرَبِيَّة and (English) 45%",
        "a👩‍👩‍👧ש🇫🇷ב",
        "\u{202E}abc",
        "\u{0301}\u{200D}א\0",
        "א\u{2029}b\u{2067}ג",
        "\u{2067}a",
    ];
    for text in texts {
        for right in [true, false] {
            for offset in (0..=text.len()).filter(|at| is_grapheme_boundary(text, *at)) {
                for side in [Before, After] {
                    let stops = walk(text, (offset, side), right);
                    assert!(stops.iter().all(|at| is_grapheme_boundary(text, *at)), "{text:?}");
                }
            }
        }
    }
    // An offset past the end or inside a character still answers.
    assert!(visual_step("אב", 99, After, true).is_some());
    assert!(visual_step("אב", 1, After, true).is_some());
}

#[test]
fn a_line_edge_leads_to_the_line_read_next() {
    let text = "אב\nגד";
    assert_eq!(visual_step(text, 4, Before, false), Some(Step::To(5, After)));
    assert_eq!(visual_step(text, 5, After, true), Some(Step::To(4, Before)));
    assert_eq!(visual_step(text, 9, Before, false), Some(Step::Leave(true)));
}

#[test]
fn a_range_collapses_to_the_end_drawn_that_way() {
    assert_eq!(visual_collapse("abc", 0..2, true), None);
    assert_eq!(visual_collapse("אבג", 0..4, true), Some((0, After)));
    assert_eq!(visual_collapse("אבג", 0..4, false), Some((4, Before)));
    assert_eq!(visual_collapse("ab אב", 0..2, true), Some((2, Before)));
    assert_eq!(visual_collapse("אב\nגד", 0..7, false), Some((7, Before)));
}
