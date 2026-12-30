// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text that reads right to left, shaped by the real text system: rows are
//! cut in reading order, and the caret, clicks and keys agree with what is
//! drawn.

use editor_gpui::e2e::{Check, Scenario, Step, Target, TestWindow};
use editor_model::{BlockId, is_grapheme_boundary};
use ui::base::text::editor_host::{Caret, LeafGeometry};
use ui::{Pixels, Point, point, px};

use crate::e2e_harness::Case;

// Geometry probes and scripted inputs can open several windows in one
// test. Keep their numbered frames together under the runner's case name.
struct Recording {
    name: &'static str,
    frames: usize,
}

impl Recording {
    fn open(&mut self, scenario: &Scenario) -> TestWindow {
        let mut window = TestWindow::open(scenario).expect("a window");
        if std::env::var_os("EDITOR_E2E_RECORD").is_some() {
            window.shot(&format!("frame-{:05}", self.frames)).expect("geometry frame");
            self.frames += 1;
        }
        window
    }

    fn play(&mut self, scenario: Scenario) {
        if let Err(failure) = TestWindow::play_part(scenario, &mut self.frames) {
            panic!("{failure}");
        }
    }
}

macro_rules! case {
    ($name:literal, $run:ident) => {
        Case {
            name: $name,
            ignore: None,
            run: || {
                let mut recording = Recording { name: $name, frames: 0 };
                $run(&mut recording);
                if recording.frames > 0 {
                    println!("recording {} {}", recording.name, recording.frames);
                }
            },
        }
    };
}

pub const CASES: &[Case] = &[
    case!("right_to_left_rows_are_cut_in_reading_order", rows_are_cut_in_reading_order),
    case!("a_click_where_a_caret_is_drawn_keeps_it_there", clicks_agree_with_carets),
    case!("keys_follow_wrapped_right_to_left_rows", keys_follow_wrapped_rows),
    #[cfg(feature = "bidi-direction")]
    case!("every_line_is_set_in_its_blocks_direction", lines_take_the_blocks_direction),
];

const HEBREW: &str = "\u{5E9}\u{5DC}\u{5D5}\u{5DD} \u{5E2}\u{5D5}\u{5DC}\u{5DD} ";

/// A document of one block: `text`, over several rows.
fn open(
    recording: &mut Recording,
    prefix: &str,
    text: &str,
    times: usize,
) -> (TestWindow, BlockId, String) {
    let markdown = format!("{prefix}{}\n", text.repeat(times).trim_end());
    let scenario = Scenario::new(recording.name, &[], Box::leak(markdown.into_boxed_str()));
    let mut window = recording.open(&scenario);
    let (id, text) = window.read(|editors, cx| {
        let doc = editors[0].read(cx).state().read(cx).snapshot();
        let id = doc.flat()[0];
        (id, doc.get(id).expect("a block").content.text().to_string())
    });
    (window, id, text)
}

fn leaf(window: &mut TestWindow, id: BlockId) -> LeafGeometry {
    window.read(|editors, cx| editors[0].read(cx).leaf_geometry(id)).expect("text")
}

fn offsets(text: &str) -> Vec<usize> {
    (0..=text.len()).filter(|at| is_grapheme_boundary(text, *at)).collect()
}

fn near(a: Point<Pixels>, b: Point<Pixels>) -> bool {
    (a.x - b.x).abs() < px(1.) && (a.y - b.y).abs() < px(1.)
}

fn rows_are_cut_in_reading_order(recording: &mut Recording) {
    for prefix in ["", "# ", "- ", "1. ", "- [ ] ", "> "] {
        let (mut window, id, text) = open(recording, prefix, HEBREW, 40);
        let leaf = leaf(&mut window, id);
        let bounds = leaf.bounds();
        assert!(bounds.size.height > leaf.line_height() * 1.5, "{prefix:?} wraps");
        let first = leaf.position_for_caret(Caret::new(0));
        assert!(first.x > bounds.right() - px(4.), "{prefix:?} starts at the right");
        let mut last = first;
        for at in offsets(&text).into_iter().skip(1) {
            let here = leaf.position_for_caret(Caret::new(at));
            let inside = here.x > bounds.left() - px(8.) && here.x < bounds.right() + px(1.);
            assert!(inside, "{prefix:?} {at}: {here:?} outside {bounds:?}");
            let on =
                here.y > last.y + px(1.) || (near(point(here.x, last.y), here) && here.x <= last.x);
            assert!(on, "{prefix:?} {at}: {here:?} after {last:?}");
            last = here;
        }
    }
}

fn clicks_agree_with_carets(recording: &mut Recording) {
    let texts = [
        HEBREW.to_owned(),
        // Vowel marks: several glyphs in one character.
        "\u{627}\u{644}\u{639}\u{64E}\u{631}\u{64E}\u{628}\u{650}\u{64A}\u{651}\u{64E}\u{629} "
            .to_owned(),
        format!("{HEBREW}123 45% "),
        format!("abc {HEBREW}def "),
        format!("{HEBREW}abc {HEBREW}"),
        // Rows that end in several spaces.
        "abc   \u{5E9}\u{5DC}\u{5D5}\u{5DD}   def   ".to_owned(),
        "\u{5E9}\u{5DC}\u{5D5}\u{5DD}   abc   \u{5E2}\u{5D5}\u{5DC}\u{5DD}   ".to_owned(),
    ];
    for unit in &texts {
        // Letters before the text move where its rows are cut.
        for (times, shift) in [(1, 0)].into_iter().chain((0..30).step_by(3).map(|n| (30, n))) {
            let (mut window, id, text) = open(recording, &"i".repeat(shift), unit, times);
            let leaf = leaf(&mut window, id);
            let down = point(px(0.), leaf.line_height() * 0.5);
            for at in offsets(&text) {
                for caret in [Caret::new(at), Caret::upstream(at)] {
                    let drawn = leaf.position_for_caret(caret);
                    let hit = leaf.caret_for_position(drawn + down);
                    let again = leaf.position_for_caret(hit);
                    assert!(near(again, drawn), "{text:?} {caret:?}: {drawn:?}, {hit:?} {again:?}");
                }
            }
        }
    }
}

fn keys_follow_wrapped_rows(recording: &mut Recording) {
    let (mut window, id, text) = open(recording, "", HEBREW, 40);
    let geometry = leaf(&mut window, id);
    let row = |at: usize| geometry.position_for_caret(Caret::new(at)).y;
    let wrap = offsets(&text).into_iter().find(|at| row(*at) > row(0) + px(1.)).expect("a wrap");
    let letter = |at: usize| text[at..].chars().next().map_or(0, char::len_utf8);
    let source: &'static str = Box::leak(format!("{text}\n").into_boxed_str());
    let name = recording.name;
    let start = || {
        Scenario::new(name, &[], source)
            .then(Step::Shot("wrapped"))
            .click(Target::Text { block: 0, offset: 2 })
    };
    recording.play(start().expect(Check::Caret(0, 2)).keys("end").expect(Check::Caret(0, wrap)));
    // End stays on its row, Home goes back along it, and Left reads on.
    recording.play(start().keys("end end").expect(Check::Caret(0, wrap)));
    recording.play(start().keys("end home").expect(Check::Caret(0, 0)));
    recording.play(start().keys("end left").expect(Check::Caret(0, wrap + letter(wrap))));
    recording.play(start().keys("end left right").expect(Check::Caret(0, wrap)));
    recording.play(start().keys("end left right right").expect(Check::Caret(0, wrap - 1)));
    // Down and Up keep the caret's place across.
    recording.play(start().keys("down up").expect(Check::Caret(0, 2)));
    recording.play(start().keys("down home").expect(Check::Caret(0, wrap)));
}

#[cfg(feature = "bidi-direction")]
fn lines_take_the_blocks_direction(recording: &mut Recording) {
    let scenario = Scenario::new(recording.name, &[], "\u{5E9}\u{5DC}\u{5D5}\u{5DD}\n\n12!\n");
    let mut window = recording.open(&scenario);
    let id = window.read(|editors, cx| editors[0].read(cx).state().read(cx).snapshot().flat()[1]);
    let leaf = leaf(&mut window, id);
    let x = |caret| leaf.position_for_caret(caret).x;
    // Drawn "!12": the end of the text is at its left.
    assert!(x(Caret::upstream(3)) < x(Caret::new(0)), "the full stop side");
    let scenario =
        Scenario::new(recording.name, &[], "\u{5E9}\u{5DC}\u{5D5}\u{5DD}\n\n12!\n\n\u{5D0}\n");
    recording.play(
        scenario
            .click(Target::Text { block: 1, offset: 2 })
            .keys("end")
            .expect(Check::Caret(1, 3))
            .keys("left")
            .expect(Check::Caret(2, 0)),
    );
}
