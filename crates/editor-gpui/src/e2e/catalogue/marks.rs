// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Marks (features 58 to 63): highlight, text color, the trailing
//! edge and marks pending at a caret.

use editor_model::{Content, Marks};

use crate::e2e::script::{Check, Probe, Scenario, Target};

/// The marks of the first block at a byte offset.
fn marks_at((view, cx): Probe, at: usize) -> Result<Marks, String> {
    let doc = view.state().read(cx).snapshot();
    match &doc.get(doc.flat()[0]).ok_or("no block")?.content {
        Content::Inline(text) => Ok(text.marks_at(at)),
        _ => Err("no rich text".to_owned()),
    }
}

fn highlighted(probe: Probe) -> Result<(), String> {
    let marks = marks_at(probe, 1)?;
    if marks.highlight.is_some() { Ok(()) } else { Err(format!("{marks:?}")) }
}

fn colored(probe: Probe) -> Result<(), String> {
    let marks = marks_at(probe, 1)?;
    if marks.color.is_some() { Ok(()) } else { Err(format!("{marks:?}")) }
}

/// "ab" bold and "c" typed after it: bold grows; code does not.
fn bold_grew(probe: Probe) -> Result<(), String> {
    let marks = marks_at(probe, 2)?;
    if marks.bold { Ok(()) } else { Err("typed text is not bold".to_owned()) }
}

/// The runs of "abcdef" after bold on "bcd" and italic on "cd".
fn runs_as_marked((view, cx): Probe) -> Result<(), String> {
    let doc = view.state().read(cx).snapshot();
    let Content::Inline(text) = &doc.get(doc.flat()[0]).ok_or("no block")?.content else {
        return Err("no rich text".to_owned());
    };
    let got: Vec<_> =
        text.runs().iter().map(|run| (run.len, run.marks.bold, run.marks.italic)).collect();
    let want = vec![(1, false, false), (1, true, false), (2, true, true), (2, false, false)];
    if got == want { Ok(()) } else { Err(format!("runs {got:?}")) }
}

pub fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario::new("mark_runs_stay_valid", &[4], "abcdef\n")
            .click(Target::Text { block: 0, offset: 1 })
            .keys("shift-right shift-right shift-right secondary-b")
            .click(Target::Text { block: 0, offset: 2 })
            .keys("shift-right shift-right secondary-i")
            .expect(Check::Custom("runs", runs_as_marked)),
        Scenario::new("highlight_by_key", &[60], "bright\n")
            .keys("shift-end secondary-shift-h")
            .expect(Check::Custom("highlighted", highlighted))
            .keys("right")
            .shot("highlight"),
        Scenario::new("text_color_from_the_toolbar_keys", &[61, 83], "colored\n")
            .keys("shift-end alt-f10")
            .keys("right right right right right right enter")
            .shot("palette")
            .keys("right enter")
            .expect(Check::Custom("colored", colored)),
        Scenario::new("bold_grows_at_its_trailing_edge_and_code_does_not", &[62], "**ab** `cd`\n")
            .click(Target::Text { block: 0, offset: 2 })
            .typed("x")
            .expect(Check::Custom("bold grew", bold_grew))
            .click(Target::End(0))
            .typed("y")
            .markdown("**abx** `cd`y\n"),
        Scenario::new("marks_wait_at_a_caret", &[63], "plain\n")
            .click(Target::End(0))
            .typed(" ")
            .keys("secondary-b")
            .typed("bold")
            .keys("secondary-b")
            .typed(" back")
            .markdown("plain **bold** back\n"),
    ]
}
