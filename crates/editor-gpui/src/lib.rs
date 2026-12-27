// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The editor view.
//!
//! [`EditorState`] holds one document, its selection and its undo
//! history, and turns key presses into transactions. [`EditorView`]
//! draws the document through the component library's text seam and
//! routes the pointer, the keyboard and platform text input to the
//! state. Handlers change the model; render builds a frame from a
//! snapshot; paint only reads.

// Derives and attributes from the component library expand to paths
// under this name.
extern crate ui as gpui;

mod actions;
mod announce;
mod app_keys;
mod blink;
mod block_handle;
mod block_menu;
mod block_menu_view;
mod block_tunes;
mod blocks;
mod bookmarks;
mod buttons;
mod calendar;
mod callout;
mod cell_drag;
mod cell_extend;
mod cell_heights;
mod cell_keys;
mod cell_paint;
mod cell_paste;
mod clipboard;
mod code;
mod colors;
mod columns_view;
mod commands;
mod compose;
mod contents;
mod custom;
mod direction;
mod drag;
#[cfg(feature = "e2e")]
pub mod e2e;
pub mod embed_rows;
mod embeds;
mod events;
pub mod extend;
mod files_in;
mod find;
mod find_bar;
mod find_reads;
mod find_search;
mod flat;
mod floating;
mod focused_text;
mod guard;
pub mod host;
mod host_types;
mod import;
mod input;
mod keys;
mod labels;
mod lazy_rows;
mod lines;
mod link;
mod media;
mod media_rows;
mod mention_dates;
mod mentions;
mod menu;
mod motion;
mod moves;
mod nodes;
mod open;
mod peers;
mod picker_keys;
mod preset;
mod projection;
mod row_roles;
mod rows;
mod state;
mod surface;
mod sync;
mod synced;
mod synced_edits;
mod synced_rows;
mod synced_view;
mod table_chrome;
mod table_columns;
mod table_drag;
mod table_menu;
mod table_motion;
mod table_roles;
mod table_scroll;
mod table_view;
mod templates;
mod toggle;
mod toolbar;
mod units;
mod unknown;
mod view;
mod view_frame;

pub use actions::*;
pub use announce::Announcement;
pub use block_menu::{
    BlockAction, BlockMenu, block_link, block_menu_rows, linked_block, turn_into_entries,
    turn_into_entries_of,
};
pub use buttons::CHOOSE_ACTION;
pub use callout::{CALLOUT_ICONS, callout_icon};
pub use clipboard::Copied;
pub use code::{CODE_LANGUAGES, code_language, language_label};
pub use colors::TEXT_COLORS;
pub use contents::NO_HEADINGS;
pub use drag::BlockDrag;
pub use embed_rows::{CHOOSE_EMBED, MOST_CARD_LINES, OPEN_EMBED};
pub use files_in::{MOST_FILES_IN, MOST_PASTED_BYTES, clipboard_files, path_file};
pub use find::Find;
pub use find_bar::{REPLACE_BUTTONS, ReplaceButton};
#[doc(hidden)]
pub use find_search::NEAR as FIND_NEAR;
pub use focused_text::{FocusedText, focused_text};
pub use keys::SubmitPolicy;
pub use labels::MOST_LIVE_LABELS;
pub use link::openable;
pub use media::{MOST_UPLOADS, UploadStatus};
pub use media_rows::{CHOOSE_FILE, CHOOSE_IMAGE, REMOVE, RETRY};
pub use mention_dates::{NAMED_DAYS, date_hits};
pub use mentions::{
    MOST_DETAIL_BYTES, MOST_HITS, MOST_ICON_BYTES, MentionMenu, STANDARD_MENTION_KINDS,
};
pub use menu::InsertMenu;
pub use nodes::{PLACEHOLDER, atom_label, hint_for};
pub use preset::{COMPACT_KINDS, Preset};
pub use projection::ProjectionCounts;
pub use state::{EditorEvent, EditorState};
pub use synced::SharedStatus;
pub use synced_rows::{CLOSED_SYNCED, MISSING_SYNCED, OPENING_SYNCED, RETRY_SYNCED};
pub use table_chrome::TableChrome;
pub use table_menu::{COLUMN_MENU, HEADER_SWITCHES, ROW_MENU, TableLines};
#[doc(hidden)]
pub use table_scroll::TableCounts;
pub use table_view::{EMPTY_TABLE, TABLE_FLAGGED};
pub use templates::{MOST_TEMPLATES, TEMPLATE_GROUP};
pub use toolbar::{FORMAT_BUTTONS, FormatButton};
pub use unknown::unknown_first_line;
pub use view::EditorView;

/// Registers the editor's key bindings. Call once at start-up.
pub fn init(cx: &mut ui::App) {
    actions::bind_keys(cx);
}
