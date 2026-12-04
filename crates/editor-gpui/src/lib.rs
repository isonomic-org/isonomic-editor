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
mod blink;
mod block_menu;
mod blocks;
mod callout;
mod clipboard;
mod code;
mod colors;
mod contents;
mod drag;
mod find;
mod host;
mod input;
mod keys;
mod lines;
mod link;
mod media;
mod media_view;
mod menu;
mod motion;
mod moves;
mod nodes;
mod open;
mod preset;
mod rows;
mod state;
mod surface;
mod toggle;
mod toolbar;
mod units;
mod view;

pub use actions::*;
pub use block_menu::{
    BlockAction, BlockMenu, block_link, block_menu_rows, linked_block, turn_into_entries,
};
pub use callout::CALLOUT_ICONS;
pub use clipboard::Copied;
pub use code::{CODE_LANGUAGES, code_language, language_label};
pub use colors::TEXT_COLORS;
pub use contents::NO_HEADINGS;
pub use drag::BlockDrag;
pub use find::{Find, REPLACE_BUTTONS, ReplaceButton};
pub use host::{FileRef, FileSource, Host, HostError, HostTask, ImageLoad, IncomingFile, NoHost};
pub use keys::SubmitPolicy;
pub use link::openable;
pub use media::{file_size, is_media};
pub use media_view::{IMAGE_LOADING, IMAGE_UNAVAILABLE};
pub use menu::InsertMenu;
pub use nodes::{PLACEHOLDER, hint_for};
pub use preset::{COMPACT_KINDS, Preset};
pub use state::{EditorEvent, EditorState, PasteNotice};
pub use toolbar::{FORMAT_BUTTONS, FormatButton};
pub use view::EditorView;

/// Registers the editor's key bindings. Call once at start-up.
pub fn init(cx: &mut ui::App) {
    actions::bind_keys(cx);
}
