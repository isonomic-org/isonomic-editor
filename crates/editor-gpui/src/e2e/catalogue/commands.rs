// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Commands and normalization (features 21 to 39), as keys and clicks.

use crate::e2e::script::{Check, Scenario, Step, Target};

fn click_n(at: Target, clicks: usize) -> Step {
    Step::Click { at, clicks, shift: false, secondary: false }
}

pub fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario::new("typing_inserts_text_of_every_script", &[21], "")
            .typed("Hello, wörld 漢字 👩‍👩‍👧 مرحبا")
            .markdown("Hello, wörld 漢字 👩‍👩‍👧 مرحبا\n")
            .shot("typed"),
        Scenario::new("delete_by_character_word_and_selection", &[22], "alpha beta gamma 👩‍👩‍👧\n")
            .click(Target::End(0))
            .keys("backspace")
            .expect(Check::Text(0, "alpha beta gamma ".to_owned()))
            .keys("word-backspace")
            .expect(Check::Text(0, "alpha beta ".to_owned()))
            .then(click_n(Target::Text { block: 0, offset: 2 }, 2))
            .expect(Check::Selected("alpha".to_owned()))
            .keys("backspace")
            .expect(Check::Text(0, " beta ".to_owned()))
            .keys("delete")
            .expect(Check::Text(0, "beta ".to_owned())),
        Scenario::new("delete_to_the_line_edges", &[23], "one two three\n")
            .click(Target::Text { block: 0, offset: 4 })
            .keys("line-backspace")
            .markdown("two three\n")
            .keys("right right right line-delete")
            .markdown("two\n"),
        Scenario::new("enter_splits_a_block", &[24], "onetwo\n")
            .click(Target::Text { block: 0, offset: 3 })
            .keys("enter")
            .markdown("one\n\ntwo\n")
            .expect(Check::Caret(1, 0)),
        Scenario::new("backspace_and_delete_join_blocks", &[25], "one\n\ntwo\n\nthree\n")
            .click(Target::Text { block: 1, offset: 0 })
            .keys("backspace")
            .markdown("onetwo\n\nthree\n")
            .expect(Check::Caret(0, 3))
            .keys("end delete")
            .markdown("onetwothree\n"),
        Scenario::new("tab_indents_and_shift_tab_outdents", &[26], "- a\n- b\n- c\n")
            .click(Target::End(1))
            .keys("tab")
            .markdown("- a\n  - b\n- c\n")
            .keys("shift-tab")
            .markdown("- a\n- b\n- c\n"),
        Scenario::new("blocks_move_up_and_down_by_keys", &[27], "a\n\nb\n\nc\n")
            .click(Target::End(1))
            .keys("escape alt-shift-up")
            .markdown("b\n\na\n\nc\n")
            .keys("alt-shift-down alt-shift-down")
            .markdown("a\n\nc\n\nb\n")
            .keys("secondary-z")
            .markdown("a\n\nb\n\nc\n"),
        Scenario::new("mark_keys_toggle_on_and_off", &[28, 58], "alpha beta\n")
            .then(click_n(Target::Text { block: 0, offset: 1 }, 2))
            .keys("secondary-b")
            .markdown("**alpha** beta\n")
            .keys("secondary-b")
            .markdown("alpha beta\n")
            .keys("secondary-i secondary-u")
            .keys("secondary-shift-x secondary-e")
            .shot("all-marks")
            .keys("secondary-z secondary-z secondary-z secondary-z")
            .markdown("alpha beta\n"),
        Scenario::new("the_link_bar_sets_and_removes_a_link", &[29, 59, 85], "see docs\n")
            .then(click_n(Target::Text { block: 0, offset: 5 }, 2))
            .keys("secondary-k")
            .shot("link-bar")
            .typed("https://example.com")
            .keys("enter")
            .markdown("see [docs](https://example.com)\n")
            .then(click_n(Target::Text { block: 0, offset: 5 }, 2))
            .keys("secondary-k secondary-a backspace enter")
            .markdown("see docs\n"),
        Scenario::new("block_type_keys_convert", &[30], "text\n")
            .click(Target::End(0))
            .keys("secondary-alt-1")
            .expect(Check::Kind(0, "heading"))
            .keys("secondary-alt-5")
            .expect(Check::Kind(0, "bulleted_list"))
            .keys("secondary-alt-4")
            .expect(Check::Kind(0, "todo"))
            .keys("secondary-alt-7")
            .expect(Check::Kind(0, "quote"))
            .keys("secondary-alt-0")
            .markdown("text\n"),
        Scenario::new("a_click_on_the_box_ticks_a_todo", &[31, 44], "- [ ] task\n")
            .click(Target::Before(0, 12.))
            .markdown("- [x] task\n")
            .click(Target::Before(0, 12.))
            .markdown("- [ ] task\n"),
        Scenario::new("select_all_grows_in_steps", &[32], "one two\n\nthree\n")
            .click(Target::Text { block: 0, offset: 2 })
            .keys("secondary-a")
            .expect(Check::Selected("one two".to_owned()))
            .keys("secondary-a")
            .expect(Check::BlocksSelected(vec![0]))
            .keys("secondary-a")
            .expect(Check::BlocksSelected(vec![0, 1])),
        Scenario::new("the_block_menu_duplicates", &[33, 81], "alpha\n\nbeta\n")
            .click(Target::Handle(0))
            .expect(Check::BlockMenuOpen(true))
            .shot("block-menu")
            .keys("up up up up up enter")
            .markdown("alpha\n\nalpha\n\nbeta\n")
            .expect(Check::BlockMenuOpen(false)),
        Scenario::new("paste_markdown_as_text_or_blocks", &[34, 73], "start\n")
            .then(Step::Clipboard("**bold** words".to_owned()))
            .click(Target::End(0))
            .keys("space secondary-v")
            .markdown("start **bold** words\n")
            .then(Step::Clipboard("# Title\n\n- item\n".to_owned()))
            .keys("enter secondary-v")
            .expect(Check::Kind(1, "heading"))
            .expect(Check::Kind(2, "bulleted_list")),
        Scenario::new("normalization_keeps_a_text_block_last", &[35], "one\n\n---\n")
            .keys("secondary-a secondary-a secondary-a backspace")
            .expect(Check::Blocks(1))
            .expect(Check::Kind(0, "paragraph"))
            .typed("again")
            .markdown("again\n"),
        Scenario::new("enter_and_backspace_leave_a_list", &[36], "- item\n")
            .click(Target::End(0))
            .keys("enter")
            .expect(Check::Kind(1, "bulleted_list"))
            .keys("enter")
            .expect(Check::Kind(1, "paragraph"))
            .typed("after")
            .markdown("- item\n\nafter\n")
            .click(Target::Text { block: 0, offset: 0 })
            .keys("backspace")
            .expect(Check::Kind(0, "paragraph")),
        Scenario::new("escape_lifts_and_arrows_step_blocks", &[37], "a\n\nb\n\nc\n\nd\n")
            .click(Target::End(1))
            .keys("escape")
            .expect(Check::BlocksSelected(vec![1]))
            .keys("down")
            .expect(Check::BlocksSelected(vec![2]))
            .keys("shift-down")
            .expect(Check::BlocksSelected(vec![2, 3]))
            .keys("shift-up shift-up")
            .expect(Check::BlocksSelected(vec![1, 2]))
            .shot("block-selection"),
    ]
}
