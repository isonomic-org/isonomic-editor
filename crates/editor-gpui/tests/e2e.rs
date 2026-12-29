// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The end-to-end suite: every scenario of the catalogue, played into
//! a headless window. A scenario that shows a logged bug is ignored
//! with its number from `docs/qa/ui-bugs.md`; `--include-ignored`
//! plays those too. Set `EDITOR_E2E_SHOTS` to a folder to save a
//! screenshot at the end of each scenario, and where one fails.
//!
//! The cases run on the main thread (`e2e_harness`), which macOS needs.

#[cfg(not(feature = "fast"))]
mod e2e_direction;
mod e2e_harness;

use e2e_harness::Case;
use editor_gpui::e2e::{TestWindow, UNCOVERED, catalogue, entry};

fn play(name: &str) {
    let scenario = entry(name).unwrap_or_else(|| panic!("no scenario {name}"));
    if let Err(failure) = TestWindow::play(scenario) {
        panic!("{failure}");
    }
}

/// A scenario's case, ignored with its bug's number (an `ignore`
/// attribute naming it) while it shows one.
macro_rules! scenarios {
    ($($(#[ignore = $why:literal])? $name:ident,)*) => {
        const CASES: &[Case] = &[$(
            Case {
                name: stringify!($name),
                ignore: ignored!($($why)?),
                run: || play(stringify!($name)),
            },
        )*];

        const NAMES: &[&str] = &[$(stringify!($name)),*];
    };
}

macro_rules! ignored {
    () => {
        None
    };
    ($why:literal) => {
        Some($why)
    };
}

fn main() {
    let check = Case {
        name: "every_scenario_has_a_test_and_every_feature_is_listed",
        ignore: None,
        run: every_scenario_has_a_test_and_every_feature_is_listed,
    };
    // The optional backend still cuts right-to-left lines as drawn.
    #[cfg(not(feature = "fast"))]
    let direction = e2e_direction::CASES;
    #[cfg(feature = "fast")]
    let direction: &[Case] = &[];
    let cases: Vec<Case> = std::iter::once(check)
        .chain(direction.iter().chain(CASES).map(|case| Case {
            name: case.name,
            ignore: case.ignore,
            run: case.run,
        }))
        .collect();
    e2e_harness::main(&cases);
}

scenarios! {
    // The document model and the store.
    ids_stay_and_are_never_used_again,
    content_kinds_rich_plain_none,
    child_policies_refuse_and_accept,
    an_atom_is_one_character,
    unknown_types_are_kept,
    an_unknown_block_is_a_block_without_text,
    props_have_defaults,
    each_block_has_its_revision,
    a_paste_is_one_transaction,
    undo_takes_back_only_local_changes,
    typing_coalesces_into_one_undo_step,
    the_caret_holds_through_a_remote_insert,
    two_editors_converge,
    // Commands and normalization.
    typing_inserts_text_of_every_script,
    delete_by_character_word_and_selection,
    delete_to_the_line_edges,
    enter_splits_a_block,
    backspace_and_delete_join_blocks,
    tab_indents_and_shift_tab_outdents,
    blocks_move_up_and_down_by_keys,
    mark_keys_toggle_on_and_off,
    the_link_bar_sets_and_removes_a_link,
    block_type_keys_convert,
    a_click_on_the_box_ticks_a_todo,
    select_all_grows_in_steps,
    the_block_menu_duplicates,
    paste_markdown_as_text_or_blocks,
    normalization_keeps_a_text_block_last,
    enter_and_backspace_leave_a_list,
    escape_lifts_and_arrows_step_blocks,
    // Blocks.
    paragraphs_are_typed_and_split,
    headings_of_three_levels,
    a_bulleted_list_grows_with_enter,
    a_numbered_list_is_numbered_when_drawn,
    a_todo_is_typed_and_ticked,
    a_quote_is_typed,
    a_divider_is_typed,
    a_code_block_takes_a_language,
    a_callout_from_the_insert_menu,
    a_toggle_collapses_its_children,
    a_table_of_contents_goes_to_a_heading,
    // Marks.
    mark_runs_stay_valid,
    highlight_by_key,
    text_color_from_the_toolbar_keys,
    bold_grows_at_its_trailing_edge_and_code_does_not,
    marks_wait_at_a_caret,
    // Input.
    keys_move_by_character_word_line_document,
    end_and_down_stop_at_a_soft_wrap,
    more_input_rules,
    an_input_method_composes_as_one_step,
    nothing_fires_while_composing,
    clicks_place_extend_and_select,
    a_drag_selects_across_blocks,
    a_drag_past_the_bottom_scrolls,
    a_block_dragged_past_the_bottom_scrolls,
    a_block_dragged_by_its_handle_moves,
    escape_puts_a_dragged_block_back,
    the_closed_hand_and_a_line_while_dragging,
    the_pointing_hand_over_a_todo_box,
    copy_and_cut_as_markdown,
    paste_as_plain_text,
    copied_blocks_paste_with_fresh_ids,
    the_typed_payload_keeps_color,
    compact_submits_on_enter,
    an_oversized_paste_degrades,
    // Chrome and drawing.
    the_insert_menu_filters_and_turns,
    escape_closes_the_insert_menu_and_keeps_the_text,
    a_click_on_an_insert_menu_entry,
    the_block_menu_turns_moves_and_deletes,
    copy_link_and_follow_it,
    the_toolbar_shows_on_a_selection_and_bolds,
    the_toolbar_takes_the_keys,
    a_placeholder_in_an_empty_block,
    find_shades_and_steps_through_matches,
    replace_all_is_one_undo_step,
    read_only_takes_no_edits,
    compact_offers_fewer_types,
    only_rows_in_view_are_drawn,
    // Two editors.
    both_type_in_one_block_at_once,
    a_remote_delete_of_the_block_with_the_caret,
    undo_after_a_remote_edit_in_the_same_block,
    a_composition_while_a_remote_edit_arrives,
    a_dragged_block_reaches_the_other_editor,
    a_remote_split_before_the_caret,
    // Combined interactions.
    right_to_left_rows_and_arrows,
    typing_replaces_a_dragged_selection,
    a_triple_click_then_typing_replaces_the_block,
    shift_click_across_blocks_then_backspace,
    cut_and_paste_whole_blocks,
    delete_removes_selected_blocks,
    select_all_then_type_replaces_everything,
    a_slash_inside_a_word_opens_no_menu,
    enter_in_a_heading_and_backspace_at_its_start,
    read_only_ignores_paste_and_cut,
    the_toolbar_leaves_the_search_field_clear,
    undo_after_a_click_on_a_todo_box,
    word_motion_over_emoji_and_cjk,
    // Tables: their menus, header switches and add bars.
    the_row_menu_inserts_above,
    the_row_menu_inserts_below,
    the_row_menu_moves_up,
    the_row_menu_moves_down,
    the_row_menu_duplicates,
    the_row_menu_clears,
    the_row_menu_deletes,
    the_column_menu_inserts_left,
    the_column_menu_inserts_right,
    the_column_menu_moves_left,
    the_column_menu_moves_right,
    the_column_menu_aligns_left,
    the_column_menu_centers,
    the_column_menu_aligns_right,
    the_column_menu_duplicates,
    the_column_menu_clears,
    the_column_menu_deletes,
    the_header_row_switch,
    the_header_column_switch,
    the_add_bars_add_a_row_and_a_column,
    a_row_dragged_by_its_grip,
    escape_puts_a_dragged_row_back,
    a_column_dragged_by_its_grip,
    a_column_border_dragged_and_double_clicked,
    table_grips_and_menus_in_light_and_dark,
    a_read_only_table_shows_no_grips_or_bars,
}

fn every_scenario_has_a_test_and_every_feature_is_listed() {
    let all = catalogue();
    for scenario in &all {
        assert!(NAMES.contains(&scenario.name), "{} has no test here", scenario.name);
    }
    for name in NAMES {
        assert!(all.iter().any(|s| s.name == *name), "{name} is not in the catalogue");
    }
    for feature in 1..=101 {
        let played = all.iter().any(|s| s.features.contains(&feature));
        let skipped = UNCOVERED.iter().any(|entry| entry.feature == feature);
        assert!(
            played != skipped,
            "feature {feature}: played {played}, listed as skipped {skipped}"
        );
    }
}
