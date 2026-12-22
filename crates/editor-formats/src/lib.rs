// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Document formats: canonical JSON, Markdown, HTML and plain text.
//!
//! Canonical JSON (`isonomic.doc/1`) is the clean structured form:
//! a tree of blocks with formatting as data. It is deterministic, so
//! two equal documents serialize to equal bytes.

mod button;
mod dates;
mod embed;
mod fit;
mod forms;
mod html;
mod html_columns;
mod html_in;
mod html_in_table;
mod html_lex;
mod html_table;
mod html_tags;
mod html_text;
mod import;
mod import_markdown;
mod json;
mod json_inline;
mod json_table;
mod markdown;
mod markdown_flank;
mod markdown_in;
mod markdown_inline;
mod markdown_lines;
mod markdown_math;
mod markdown_table;
mod markdown_table_in;
mod markdown_wrap;
mod pipe;
mod plain;
mod sanitize;
mod synced;
mod tex;
mod value;

use std::fmt;

pub use fit::Imported;
pub use forms::{FormSet, Forms, MOST_FORM_BYTES, MarkdownMode};
pub use html::{to_html, to_html_with};
pub use html_in::{from_html, from_html_with_limits};
pub use import::{Format, Import, Unknown, import};
pub use json::{FORMAT, block_to_json, from_json, to_json, to_json_head, to_json_string};
pub use markdown::{to_markdown, to_markdown_with};
pub use markdown_in::{from_markdown, from_markdown_with_limits};
pub use plain::{from_plain_text, from_plain_text_with_limits, to_plain_text, to_plain_text_with};
pub use sanitize::sanitize_html;
pub use synced::{expand_synced, read_fallback, synced_fallback};
pub use tex::typeset_tex;
pub use value::{MOST_TEXT_VALUE_LEVELS, value_from_json, value_to_json};

/// Why input could not be read as a document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormatError {
    /// The input is not well-formed.
    Syntax(String),
    /// The input is well-formed but is not a document of a version
    /// this build reads.
    Unsupported(String),
    /// The input is larger than the import limit.
    TooLarge,
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax(why) => write!(f, "malformed document: {why}"),
            Self::Unsupported(what) => write!(f, "unsupported document: {what}"),
            Self::TooLarge => f.write_str("document is larger than the import limit"),
        }
    }
}

impl std::error::Error for FormatError {}

/// The deepest nesting of arrays and objects in JSON `text`, strings
/// skipped; malformed input gives some number.
pub fn json_nesting(text: &str) -> usize {
    json::nesting(text)
}
