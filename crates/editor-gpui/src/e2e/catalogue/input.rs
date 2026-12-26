// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Input (features 64 to 78): the keys that move, input rules, input
//! methods, the pointer, dragging blocks and the clipboard.

use editor_model::{Content, Position, Selection};
use ui::CursorStyle;

use crate::e2e::script::{Check, Probe, Scenario, Step, Target};
use crate::{EditorView, Preset};

const LONG: &str = "This paragraph is long enough to wrap onto a second line in the window, \
and then a third, so that End and the arrows have soft wraps to stop at along the way here.\n\n\
After\n";

fn head((view, cx): Probe) -> Result<Position, String> {
    view.state().read(cx).selection().head().ok_or_else(|| "no head".to_owned())
}

/// The caret is in the first block, past its start and short of its end.
fn inside_first_line(probe: Probe) -> Result<(), String> {
    let at = head(probe)?;
    let doc = probe.0.state().read(probe.1).snapshot();
    let first = doc.flat()[0];
    let len = doc.get(first).ok_or("no block")?.content.text().len();
    if at.block == first && at.offset > 0 && at.offset < len {
        Ok(())
    } else {
        Err(format!("caret at {at:?}, the block is {len} bytes"))
    }
}

/// Down from the first visual line stays in the first block.
fn still_first(probe: Probe) -> Result<(), String> {
    let at = head(probe)?;
    let first = probe.0.state().read(probe.1).snapshot().flat()[0];
    if at.block == first { Ok(()) } else { Err(format!("caret left the block: {at:?}")) }
}

/// The drag held below the window scrolled to a block that was not in
/// view at first.
fn scrolled_on(probe: Probe) -> Result<(), String> {
    let at = head(probe)?;
    let flat = probe.0.state().read(probe.1).snapshot().flat();
    let ix = flat.iter().position(|id| *id == at.block).ok_or("no block")?;
    if ix > 30 { Ok(()) } else { Err(format!("the head is at block {ix}")) }
}

/// Whether the first paragraph was dropped past the 30th block.
fn first_moved_down(probe: Probe) -> Result<(), String> {
    let doc = probe.0.state().read(probe.1).snapshot();
    let flat = doc.flat();
    let ix = flat
        .iter()
        .position(|id| doc.get(*id).is_some_and(|block| block.content.text() == "Paragraph 0"))
        .ok_or("no first paragraph")?;
    if ix > 30 { Ok(()) } else { Err(format!("the first paragraph is at block {ix}")) }
}

fn ibeam((view, _): Probe) -> Result<(), String> {
    cursor(view, CursorStyle::IBeam)
}

fn closed_hand((view, _): Probe) -> Result<(), String> {
    cursor(view, CursorStyle::ClosedHand)
}

fn pointing_hand((view, _): Probe) -> Result<(), String> {
    cursor(view, CursorStyle::PointingHand)
}

fn cursor(view: &EditorView, want: CursorStyle) -> Result<(), String> {
    let got = view.pointer_cursor();
    if got == want { Ok(()) } else { Err(format!("cursor {got:?}")) }
}

fn every_id_once((view, cx): Probe) -> Result<(), String> {
    let flat = view.state().read(cx).snapshot().flat();
    let mut ids = flat.clone();
    ids.sort();
    ids.dedup();
    if ids.len() == flat.len() { Ok(()) } else { Err(format!("an ID twice in {flat:?}")) }
}

fn green_kept((view, cx): Probe) -> Result<(), String> {
    let doc = view.state().read(cx).snapshot();
    let id = *doc.flat().get(1).ok_or("no second block")?;
    match &doc.get(id).ok_or("no block")?.content {
        Content::Inline(text) if text.marks_at(6).color.is_some() => Ok(()),
        _ => Err("the color was not pasted".to_owned()),
    }
}

fn caret_at_start(state: &mut crate::EditorState, cx: &mut ui::Context<crate::EditorState>) {
    if let Some(id) = state.snapshot().flat().first().copied() {
        state.select(Selection::caret(id, 0), cx);
    }
}

fn many(count: usize) -> &'static str {
    let text: String = (0..count).map(|ix| format!("Paragraph {ix}\n\n")).collect();
    Box::leak(text.into_boxed_str())
}

pub fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario::new(
            "keys_move_by_character_word_line_document",
            &[64],
            "one two three\n\nfour\n",
        )
        .click(Target::Text { block: 0, offset: 0 })
        .keys("right")
        .expect(Check::Caret(0, 1))
        .keys("word-right")
        .expect(Check::Caret(0, 3))
        .keys("end")
        .expect(Check::Caret(0, 13))
        .keys("right")
        .expect(Check::Caret(1, 0))
        .keys("document-end")
        .expect(Check::Caret(1, 4))
        .keys("document-start")
        .expect(Check::Caret(0, 0))
        .keys("shift-word-right")
        .expect(Check::Selected("one".to_owned())),
        Scenario::new("end_and_down_stop_at_a_soft_wrap", &[65], LONG)
            .click(Target::Text { block: 0, offset: 0 })
            .keys("end")
            .expect(Check::Custom("at the wrap", inside_first_line))
            .keys("home down")
            .expect(Check::Custom("on the second line", still_first))
            .shot("wrapped"),
        Scenario::new("more_input_rules", &[66], "")
            .typed("* star")
            .expect(Check::Kind(0, "bulleted_list"))
            .keys("enter enter")
            .typed("[x] ")
            .expect(Check::Kind(1, "todo"))
            .keys("secondary-z")
            .expect(Check::Kind(1, "paragraph"))
            .expect(Check::Text(1, "[x] ".to_owned())),
        Scenario::new("an_input_method_composes_as_one_step", &[67], "")
            .then(Step::Compose(
                vec!["k".into(), "か".into(), "かん".into(), "かんじ".into()],
                "漢字".into(),
            ))
            .markdown("漢字\n")
            .keys("secondary-z")
            .markdown("\n")
            .keys("secondary-shift-z")
            .markdown("漢字\n")
            .then(Step::Compose(vec!["ㅎ".into(), "하".into(), "한".into()], "한".into()))
            .markdown("漢字한\n")
            .then(Step::ComposeCancel("x".into()))
            .markdown("漢字한\n")
            .typed("!")
            .markdown("漢字한!\n"),
        Scenario::new("nothing_fires_while_composing", &[66, 67, 79], "ab\n")
            .click(Target::End(0))
            .keys("enter")
            .then(Step::Mark("/".into()))
            .expect(Check::InsertMenuOpen(false))
            .then(Step::Mark("- ".into()))
            .expect(Check::Kind(1, "paragraph"))
            .then(Step::Mark("# ".into()))
            .expect(Check::Kind(1, "paragraph"))
            .expect(Check::InsertMenuOpen(false))
            .then(Step::Commit("\u{3042}".into()))
            .markdown("ab\n\n\u{3042}\n")
            .keys("enter")
            .then(Step::Mark("/".into()))
            .expect(Check::InsertMenuOpen(false))
            .then(Step::Commit("/".into()))
            .expect(Check::InsertMenuOpen(true)),
        Scenario::new("clicks_place_extend_and_select", &[68], "one two three\n\nfour\n")
            .click(Target::Text { block: 0, offset: 4 })
            .expect(Check::Caret(0, 4))
            .then(Step::Click {
                at: Target::Text { block: 0, offset: 7 },
                clicks: 1,
                shift: true,
                secondary: false,
            })
            .expect(Check::Selected("two".to_owned()))
            .then(Step::Click {
                at: Target::Text { block: 0, offset: 9 },
                clicks: 2,
                shift: false,
                secondary: false,
            })
            .expect(Check::Selected("three".to_owned()))
            .then(Step::Click {
                at: Target::Text { block: 0, offset: 2 },
                clicks: 3,
                shift: false,
                secondary: false,
            })
            .expect(Check::Selected("one two three".to_owned())),
        Scenario::new("a_drag_selects_across_blocks", &[69], "one two\n\nthree\n")
            .then(Step::Drag {
                from: Target::Text { block: 0, offset: 4 },
                to: Target::Text { block: 1, offset: 3 },
            })
            .expect(Check::Selected("two\n\nthr".to_owned()))
            .shot("drag-selection"),
        Scenario::new("a_drag_past_the_bottom_scrolls", &[69, 93], many(80))
            .then(Step::Click {
                at: Target::Text { block: 0, offset: 0 },
                clicks: 1,
                shift: false,
                secondary: false,
            })
            .then(Step::Press(Target::Text { block: 0, offset: 0 }))
            .then(Step::MoveHeld(Target::Point(400., 690.)))
            .then(Step::MoveHeld(Target::Point(400., 698.)))
            .then(Step::Pause(1500))
            .expect(Check::Custom("scrolled", scrolled_on))
            .then(Step::Release(Target::Point(400., 698.))),
        Scenario::new("a_block_dragged_past_the_bottom_scrolls", &[70], many(80))
            .then(Step::Press(Target::Handle(0)))
            .then(Step::MoveHeld(Target::InRow(1, 0.75)))
            .then(Step::MoveHeld(Target::Point(400., 690.)))
            .then(Step::MoveHeld(Target::Point(400., 698.)))
            .then(Step::Pause(1500))
            .then(Step::Release(Target::Point(400., 698.)))
            .expect(Check::Custom("dropped far down", first_moved_down)),
        Scenario::new(
            "a_block_dragged_by_its_handle_moves",
            &[70, 80, 92],
            "one\n\ntwo\n\nthree\n",
        )
        .then(Step::Hover(Target::Text { block: 1, offset: 1 }))
        .expect(Check::Custom("the I-beam", ibeam))
        .then(Step::DragHandle { block: 0, to: Target::InRow(2, 0.75), escape: false })
        .markdown("two\n\nthree\n\none\n")
        .keys("secondary-z")
        .markdown("one\n\ntwo\n\nthree\n"),
        Scenario::new("escape_puts_a_dragged_block_back", &[70], "one\n\ntwo\n\nthree\n")
            .then(Step::DragHandle { block: 0, to: Target::InRow(2, 0.75), escape: true })
            .markdown("one\n\ntwo\n\nthree\n")
            .expect(Check::Custom("not grabbing", ibeam)),
        Scenario::new("the_closed_hand_and_a_line_while_dragging", &[70, 92], "one\n\ntwo\n")
            .then(Step::Press(Target::Handle(0)))
            .then(Step::MoveHeld(Target::InRow(1, 0.5)))
            .then(Step::MoveHeld(Target::InRow(1, 0.8)))
            .expect(Check::Custom("the closed hand", closed_hand))
            .shot("drop-line")
            .then(Step::Release(Target::InRow(1, 0.8)))
            .markdown("two\n\none\n"),
        Scenario::new("the_pointing_hand_over_a_todo_box", &[92], "- [ ] task\n")
            .then(Step::Hover(Target::Before(0, 12.)))
            .expect(Check::Custom("pointing hand", pointing_hand))
            .then(Step::Hover(Target::Text { block: 0, offset: 2 }))
            .expect(Check::Custom("I-beam", ibeam)),
        Scenario::new("copy_and_cut_as_markdown", &[72, 97], "a **bold** word\n")
            .then(Step::Click {
                at: Target::Text { block: 0, offset: 4 },
                clicks: 2,
                shift: false,
                secondary: false,
            })
            .keys("secondary-c")
            .expect(Check::Clipboard("**bold**\n".to_owned()))
            .keys("secondary-x")
            .markdown("a  word\n")
            .keys("secondary-v")
            .markdown("a **bold** word\n"),
        Scenario::new("paste_as_plain_text", &[74], "")
            .then(Step::Clipboard("# not a heading\n**not bold**".to_owned()))
            .keys("secondary-shift-v")
            .expect(Check::Blocks(2))
            .expect(Check::Kind(0, "paragraph"))
            .expect(Check::Kind(1, "paragraph"))
            .keys("secondary-z")
            .markdown("\n"),
        Scenario::new("copied_blocks_paste_with_fresh_ids", &[72, 75], "a\n\nb\n")
            .then(Step::Remember)
            .click(Target::End(0))
            .keys("escape shift-down secondary-c")
            .expect(Check::Clipboard("a\n\nb\n".to_owned()))
            .click(Target::End(1))
            .keys("enter secondary-v")
            .markdown("a\n\nb\n\na\n\nb\n")
            .expect(Check::Custom("every block ID once", every_id_once))
            .expect(Check::NoReusedIds),
        Scenario::new("the_typed_payload_keeps_color", &[75, 96], "alpha\n\nbeta\n")
            .keys("shift-end alt-f10 right right right right right right enter right enter")
            .click(Target::End(0))
            .keys("shift-home secondary-c down end secondary-v")
            .expect(Check::Custom("green kept", green_kept)),
        Scenario::new("compact_submits_on_enter", &[78, 91], "")
            .then(Step::Preset(Preset::Compact))
            .typed("message")
            .keys("enter")
            .expect(Check::Blocks(1))
            .markdown("message\n")
            .keys("shift-enter")
            .expect(Check::Blocks(2)),
        Scenario::new("an_oversized_paste_degrades", &[99], "")
            .then(Step::Clipboard("x".repeat(1_200_000)))
            .keys("secondary-shift-v")
            .then(Step::Host("the caret to the start", caret_at_start))
            .typed("ok")
            .expect(Check::Kind(0, "paragraph")),
    ]
}
