// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Editing commands, input rules and normalization.
//!
//! Every command is a pure function from a snapshot and a selection to
//! an optional [`editor_model::Transaction`]. `None` means the command
//! does not apply; nothing here mutates a document.

mod blocks;
mod build;
mod cell;
mod cell_paste;
mod code_indent;
mod columns;
mod custom;
mod drop;
mod embed;
mod equation;
mod find;
mod marks;
mod mention;
mod menu;
mod normalize;
mod outline;
mod paste;
mod replace;
mod rules;
mod structure;
mod synced;
mod table;
mod table_commands;
mod table_keys;
mod table_select;
mod template;
mod text;

pub use blocks::{BlockRange, blocks_between, lift_selection, step_blocks};
pub use build::block_ranges as selection_ranges;
pub use cell::table_of;
pub use cell_paste::{Grid, tab_grid, table_paste, table_paste_grid, table_paste_plain};
pub use code_indent::{CODE_INDENT, code_block_of, indent_code, outdent_code};
pub use columns::{
    LEAST_SHARE, MOST_COLUMNS, can_place_beside, column_shares, move_beside, set_column_widths,
};
pub use custom::{
    BlockCommand, CommandCx, CommandError, Commands, Edit, MOST_ARGS_BYTES, MOST_ARGS_DEPTH,
    MOST_COMMANDS, args_fit,
};
pub use drop::{DropPlace, can_drop, move_blocks};
pub use embed::{button_fits, insert_button, insert_embed};
pub use equation::{equation_at, inline_equation, set_equation, toggle_inline_equation};
pub use find::{Found, FoundIn, Needle, find_all, find_text, selection_found};
pub use marks::{
    selection_has, selection_value, set_color, set_link, toggle_highlight, toggle_mark,
};
pub use mention::{
    MENTION_ATOM, MENTION_TRIGGER, MOST_LABEL_BYTES, PAGE_LINK_TRIGGER, cut_to, insert_mention,
    insert_page_link, mention_atom, mention_of, mention_query, mention_trigger, page_link_query,
    page_link_trigger,
};
pub use menu::{
    MENU_TABLE, MENU_TRIGGER, choose_menu_entry, clear_menu_query, menu_query, menu_trigger,
};
pub use normalize::normalize;
pub use outline::{OutlineEntry, outline};
pub use paste::{
    copy_fragment, duplicate_blocks, insert_block, insert_fragment, paste_as_written,
    pastes_as_written, restrict_fragment,
};
pub use replace::{replace_found, replace_matches, replaceable_found, replaceable_matches};
pub use rules::{InputRule, MOST_PREFIX_BYTES, MOST_RULES, input_rule, input_rule_with};
pub use structure::{
    convert_block, indent, move_down, move_up, outdent, select_all, set_prop, set_tune,
    split_block, toggle_todo,
};
pub use synced::{blocks_to_share, insert_synced, turn_into_synced, unsync};
pub use table::{
    Axis, MoveTo, Side, TABLE, table_clear, table_duplicate_lines, table_insert,
    table_insert_lines, table_move_lines, table_remove_lines, table_set_column,
};
pub use table_commands::{TABLE_COMMANDS, table_commands};
pub use table_keys::{
    table_cell_below, table_enter, table_enter_cells, table_extend_cells, table_leave_cell,
    table_next_cell, table_previous_cell, table_step_cells,
};
pub use table_select::{Toward, cells_between, keep_selection, text_over_table};
pub use template::{block_link, insert_template, linked_block};
pub use text::{Unit, delete_backward, delete_forward, delete_selection, insert_text};
