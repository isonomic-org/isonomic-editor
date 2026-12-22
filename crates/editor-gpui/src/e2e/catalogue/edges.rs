// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Interactions that combine features: typing over a selection, the
//! clipboard with whole blocks, undo after the pointer, menus in odd
//! places, and the chrome next to each other.

use crate::e2e::script::{Check, Probe, Scenario, Step, Target};

/// The search bar's row is drawn, and the format toolbar, if it
/// shows, does not overlap it.
fn toolbar_clear_of_search((view, _): Probe) -> Result<(), String> {
    let row = view.replace_button_bounds(crate::ReplaceButton::One).ok_or("no search bar")?;
    let Some(bar) = view.format_toolbar_bounds() else { return Ok(()) };
    let (top, bottom) = (bar.origin.y, bar.origin.y + bar.size.height);
    let (row_top, row_bottom) = (row.origin.y, row.origin.y + row.size.height);
    if bottom <= row_top || top >= row_bottom {
        Ok(())
    } else {
        Err(format!(
            "the toolbar ({top:?} to {bottom:?}) covers the search row ({row_top:?} to {row_bottom:?})"
        ))
    }
}

pub fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario::new(
            "right_to_left_rows_and_arrows",
            &[101, 66],
            "# שלום עולם\n\nمرحبا abc بالعالم 123\n\nHello שלום\n\n- פריט ראשון\n\n1. פריט שני\n\n\
             - [ ] לעשות\n\n- [x] נעשה\n\n> ציטוט\n",
        )
        .then(Step::Shot("rows"))
        .click(Target::Text { block: 2, offset: 0 })
        .keys("right right right right right right right")
        .expect(Check::Caret(2, 12))
        .keys("shift-right")
        .expect(Check::Selected("ו".to_owned()))
        .then(Step::Shot("selected"))
        .keys("right right right right")
        .expect(Check::Caret(3, 0))
        .keys("left end")
        .typed("!")
        .expect(Check::Text(3, "פריט ראשון!".to_owned())),
        Scenario::new("typing_replaces_a_dragged_selection", &[69, 21], "one two\n\nthree\n")
            .then(Step::Drag {
                from: Target::Text { block: 0, offset: 4 },
                to: Target::Text { block: 1, offset: 3 },
            })
            .typed("X")
            .markdown("one Xee\n")
            .keys("secondary-z")
            .markdown("one two\n\nthree\n"),
        Scenario::new("a_triple_click_then_typing_replaces_the_block", &[68], "old text\n\nkeep\n")
            .then(Step::Click {
                at: Target::Text { block: 0, offset: 2 },
                clicks: 3,
                shift: false,
                secondary: false,
            })
            .typed("new")
            .markdown("new\n\nkeep\n"),
        Scenario::new(
            "shift_click_across_blocks_then_backspace",
            &[68, 22, 25],
            "alpha\n\nbeta\n\ngamma\n",
        )
        .click(Target::Text { block: 0, offset: 2 })
        .then(Step::Click {
            at: Target::Text { block: 2, offset: 2 },
            clicks: 1,
            shift: true,
            secondary: false,
        })
        .keys("backspace")
        .markdown("almma\n")
        .keys("secondary-z")
        .markdown("alpha\n\nbeta\n\ngamma\n"),
        Scenario::new("cut_and_paste_whole_blocks", &[72, 75, 37], "a\n\nb\n\nc\n")
            .click(Target::End(0))
            .keys("escape shift-down secondary-x")
            .markdown("c\n")
            .expect(Check::Caret(0, 0))
            .keys("secondary-v")
            .markdown("a\n\nb\n\nc\n")
            .expect(Check::Blocks(3)),
        Scenario::new("delete_removes_selected_blocks", &[37, 22], "a\n\nb\n\nc\n")
            .click(Target::End(1))
            .keys("escape backspace")
            .markdown("a\n\nc\n")
            .keys("secondary-z")
            .markdown("a\n\nb\n\nc\n"),
        Scenario::new(
            "select_all_then_type_replaces_everything",
            &[32, 21],
            "# One\n\n- two\n\nthree\n",
        )
        .click(Target::End(2))
        .keys("secondary-a secondary-a secondary-a backspace")
        .typed("fresh")
        .markdown("fresh\n"),
        Scenario::new("a_slash_inside_a_word_opens_no_menu", &[79], "and\n")
            .click(Target::Text { block: 0, offset: 1 })
            .typed("/")
            .expect(Check::InsertMenuOpen(false))
            .click(Target::End(0))
            .typed(" /")
            .expect(Check::InsertMenuOpen(true))
            .keys("escape")
            .markdown("a/nd /\n"),
        Scenario::new("enter_in_a_heading_and_backspace_at_its_start", &[24, 41, 36], "# Title\n")
            .click(Target::Text { block: 0, offset: 2 })
            .keys("enter")
            .expect(Check::Kind(0, "heading"))
            .expect(Check::Text(1, "tle".to_owned()))
            .click(Target::Text { block: 0, offset: 0 })
            .keys("backspace")
            .expect(Check::Kind(0, "paragraph")),
        Scenario::new("read_only_ignores_paste_and_cut", &[91, 34], "fixed\n")
            .then(Step::Preset(crate::Preset::ReadOnly))
            .then(Step::Clipboard("pasted".to_owned()))
            .click(Target::End(0))
            .keys("secondary-v shift-home secondary-x")
            .markdown("fixed\n"),
        Scenario::new(
            "the_toolbar_leaves_the_search_field_clear",
            &[84, 87],
            "cat\n\nconcat\n\ndog\n",
        )
        .keys("secondary-f")
        .typed("cat")
        .expect(Check::Selected("cat".to_owned()))
        .expect(Check::Custom("the search field is not covered", toolbar_clear_of_search))
        .keys("enter")
        .expect(Check::Selected("cat".to_owned()))
        .expect(Check::Custom("the search field is not covered", toolbar_clear_of_search))
        .keys("escape")
        .expect(Check::ToolbarShown(true)),
        Scenario::new("undo_after_a_click_on_a_todo_box", &[31, 13], "- [ ] one\n")
            .click(Target::Before(0, 12.))
            .click(Target::End(0))
            .typed(" more")
            .keys("secondary-z")
            .markdown("- [x] one\n")
            .keys("secondary-z")
            .markdown("- [ ] one\n"),
        Scenario::new("word_motion_over_emoji_and_cjk", &[64], "漢字 👩‍👩‍👧 end\n")
            .click(Target::Text { block: 0, offset: 0 })
            .keys("shift-right")
            .expect(Check::Selected("漢".to_owned()))
            .keys("end shift-left shift-left shift-left shift-left shift-left")
            .expect(Check::Selected("👩‍👩‍👧 end".to_owned())),
    ]
}
