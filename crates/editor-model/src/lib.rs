// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The document model: blocks, inline text, positions, selections,
//! primitive operations and the schema registry.
//!
//! This crate is headless. It names no UI framework and no replication
//! library, and it never panics on input: every fallible call returns
//! a [`ModelError`].

mod block;
mod block_ref;
mod bounds;
pub mod button;
mod checked;
mod date;
mod direction;
mod doc;
mod duplicate;
pub mod embed;
mod equation;
mod error;
mod ids;
mod inline;
mod limits;
mod marks;
mod migrate;
pub mod names;
mod nesting;
mod nodes;
mod ops;
mod position;
mod schema;
pub mod synced;
mod table;
mod table_edit;
mod tunes;
mod value;
mod visual;

pub use block::{Block, BlockDraft, BlockKind, Content, kinds};
pub use block_ref::BlockRef;
pub use button::ActionButton;
pub use checked::VERSION_KEY;
pub use date::{DATE_KIND, Date, date_atom, date_of};
pub use direction::{Direction, base_direction, block_direction, has_rtl};
pub use doc::{CellRead, Document, TABLE_KEY, TableRead};
pub use duplicate::{Duplicate, DuplicateFn};
pub use embed::Embed;
pub use equation::{EQUATION_ATOM, MOST_TEX_BYTES, TEX_KEY, equation_atom, equation_of};
pub use error::ModelError;
pub use ids::{BlockId, ColumnId, IdSource, RowId, SeqIds};
pub use inline::{
    ATOM_CHAR, Atom, InlineText, Run, is_grapheme_boundary, next_grapheme, next_word,
    prev_grapheme, prev_word, word_range,
};
pub use limits::Limits;
pub use marks::{DEFAULT_HIGHLIGHT, Mark, MarkKind, Marks};
pub use migrate::{Migrate, MigrateFn, stored_version};
#[doc(hidden)]
pub use nesting::trim_text;
pub use ops::{Changes, Intent, Normalizer, Op, Transaction};
pub use position::{Affinity, Position, Selection};
pub use schema::{
    BlockSchema, ChildPolicy, ContentKind, Enter, MOST_DECLARED_PROPS, PropDef, PropRule, PropType,
    RegisterError, Registry, has_type,
};
pub use synced::Synced;
pub use table::{
    Align, COLUMN_WIDTHS, CellKey, Column, ColumnSetting, Table, TableDraft, table_steps,
    width_fits,
};
pub use tunes::{MOST_TUNES, TuneChoice, TuneDef, TunePolicy};
pub use value::{PropValue, Props, props_size};
pub use visual::{Reading, Step, visual_collapse, visual_step};
