// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The editor for apps to embed.
//!
//! This crate is the one entry an app needs. An [`Editor`] is a cheap
//! handle over one document and the view that draws it: create one
//! empty, from Markdown or from saved bytes; put [`Editor::element`]
//! in a window; save with [`Editor::save`]; keep replicas in step
//! with [`Editor::version`], [`Editor::updates_since`] and
//! [`Editor::apply_update`], or over a connection with
//! [`Editor::link`]; hear about changes with
//! [`Editor::subscribe`]; drive it with [`Command`]s; and theme it
//! through [`theme`].
//!
//! ```no_run
//! use isonomic_editor::{Editor, Options};
//!
//! isonomic_editor::ui::application().run(|cx| {
//!     isonomic_editor::init(cx);
//!     let editor = Editor::from_markdown("# Notes\n", Options::new(1), cx);
//!     let bytes = editor.save(cx).expect("a document always saves");
//!     # let _ = bytes;
//! });
//! ```
//!
//! What this crate names is the stable surface. The crates it is built
//! from are not, and an app should not depend on them directly.
//! `docs/api.md` has the whole guide with examples.

// Derives and attributes from the component library expand to paths
// under this name.
extern crate ui as gpui;

mod change;
mod command;
mod editor;
mod error;
pub mod extend;
pub mod host;
mod inner;
pub mod live;
mod presence;
mod rich;
mod shared;
pub mod theme;

pub use change::Change;
pub use command::{Command, Mark};
pub use editor::{Editor, Mode, Options, Version};
pub use editor_model::{ActionButton, Embed};
pub use error::Error;
pub use presence::Peer;

/// The UI framework the editor is built with, so an app links the
/// same version.
pub use ui;

/// The document's vocabulary: what a selection, a position and a
/// block are.
pub mod model {
    /// A mark on a stretch of text, as `extend::Edit::add_mark` takes it.
    pub use editor_model::Mark as TextMark;
    pub use editor_model::{
        Affinity, Align, Block, BlockId, CellKey, Column, ColumnId, ColumnSetting, Content, Date,
        Document, InlineText, MarkKind, Position, RowId, Selection, Table, TableDraft, kinds,
    };

    pub use crate::rich::{InlineAtom, RichText, Span};
}

/// Importing other apps' exports with [`Editor::import`]: the formats
/// read, and what the editor met that it does not have.
pub mod import {
    pub use editor_formats::{Format, Unknown};
}

/// Sets up the editor. Call once at start-up, before any other call
/// of this crate. It initializes the component library too, unless the app
/// already has.
pub fn init(cx: &mut ui::App) {
    if !cx.has_global::<theme::Theme>() {
        ui::init(cx);
    }
    editor_gpui::init(cx);
}

/// The guide's examples, compiled as tests.
#[cfg(doctest)]
#[doc = include_str!("../../../docs/api.md")]
pub struct Guide;

/// The live editing guide, its examples compiled as tests.
#[cfg(doctest)]
#[doc = include_str!("../../../docs/live.md")]
pub struct LiveGuide;

/// The guide's second part, its examples compiled as tests.
#[cfg(doctest)]
#[doc = include_str!("../../../docs/api-more.md")]
pub struct GuideMore;

/// The guide to adding block types, its examples compiled as tests.
#[cfg(doctest)]
#[doc = include_str!("../../../docs/extending.md")]
pub struct ExtendingGuide;

/// The guide's second part, its examples compiled as tests.
#[cfg(doctest)]
#[doc = include_str!("../../../docs/extending-more.md")]
pub struct ExtendingGuideMore;

/// The guide to synced blocks, its example compiled as a test.
#[cfg(doctest)]
#[doc = include_str!("../../../docs/synced-blocks.md")]
pub struct SyncedGuide;
