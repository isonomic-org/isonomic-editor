// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Importing a document exported from another app: canonical JSON,
//! Markdown, HTML or plain text, read under the caller's limits, with a
//! report of what the editor does not have. Nothing unknown is lost
//! silently: it is kept, as text or as an unknown block, or it is named
//! in the report as left out.

use std::collections::BTreeMap;
use std::sync::Arc;

use editor_model::{BlockId, Document, IdSource, Limits, Registry};

use crate::{FormatError, fit::Imported};

/// A format a document can be imported from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Format {
    /// Canonical JSON, `isonomic.doc/1`.
    Json,
    Markdown,
    Html,
    PlainText,
}

impl Format {
    /// The format a file name's extension names, in any case: `.json`;
    /// `.md`, `.markdown`, `.mdown`, `.mkd`; `.html`, `.htm`, `.xhtml`;
    /// `.txt`, `.text`. `None` for any other.
    pub fn from_name(name: &str) -> Option<Self> {
        let (_, extension) = name.rsplit_once('.')?;
        Some(match extension.to_ascii_lowercase().as_str() {
            "json" => Self::Json,
            "md" | "markdown" | "mdown" | "mkd" => Self::Markdown,
            "html" | "htm" | "xhtml" => Self::Html,
            "txt" | "text" => Self::PlainText,
            _ => return None,
        })
    }

    /// The format `text` looks like: canonical JSON when it is an object
    /// naming this editor's format near its start, HTML when it starts
    /// with a document type, an `html` or `body` element, or a block
    /// element, and Markdown otherwise, since any text reads as
    /// Markdown.
    pub fn sniff(text: &str) -> Self {
        let start = text.trim_start_matches('\u{feff}').trim_start();
        let head: String = start.chars().take(512).collect::<String>().to_ascii_lowercase();
        if head.starts_with('{') && head.contains(&format!("\"{}\"", crate::FORMAT)) {
            return Self::Json;
        }
        let html_start = ["<!doctype html", "<html", "<body", "<meta", "<head"];
        let blocks = [
            "<p>",
            "<p ",
            "<div",
            "<h1",
            "<h2",
            "<h3",
            "<ul",
            "<ol",
            "<table",
            "<blockquote",
            "<pre",
            "<section",
            "<article",
        ];
        if html_start.iter().chain(&blocks).any(|tag| head.starts_with(tag)) {
            return Self::Html;
        }
        Self::Markdown
    }
}

/// Something the editor does not have, met while importing.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Unknown {
    /// What it was: an element such as `<blink>`, `script`, `image`,
    /// `link` (of a scheme that is not allowed), `front matter`, a
    /// block type such as `type acme.kanban`, ...
    pub what: String,
    /// How many times it was met.
    pub count: usize,
    /// Whether what it held is in the document: as text, as a code
    /// block or as an unknown block. When not, it was left out.
    pub kept: bool,
}

/// A document imported from another app's export.
#[derive(Debug)]
#[non_exhaustive]
pub struct Import {
    /// The document, held to the limits it was read under.
    pub doc: Document,
    /// The blocks whose text was cut to the text limit, or that came
    /// in flagged for passing another limit.
    pub cut: Vec<BlockId>,
    /// What the editor does not have, by what it was, in name order.
    pub unknown: Vec<Unknown>,
}

/// Counts what was met: by name, how many times and whether it was
/// kept.
#[derive(Default)]
pub(crate) struct Report(BTreeMap<String, (usize, bool)>);

impl Report {
    pub(crate) fn add(&mut self, what: impl Into<String>, count: usize, kept: bool) {
        if count == 0 {
            return;
        }
        let entry = self.0.entry(what.into()).or_insert((0, kept));
        entry.0 += count;
    }

    fn into_list(self) -> Vec<Unknown> {
        let list = self.0.into_iter();
        list.map(|(what, (count, kept))| Unknown { what, count, kept }).collect()
    }
}

/// Imports `text` read as `format` under `limits`. Input longer than
/// `limits.paste_bytes` is refused, and so is canonical JSON that is
/// malformed or of another version; any other input gives a document.
/// Markdown, HTML and plain text take fresh IDs from `ids`; canonical
/// JSON keeps the IDs it holds.
pub fn import(
    text: &str,
    format: Format,
    registry: Arc<Registry>,
    ids: &mut dyn IdSource,
    limits: Limits,
) -> Result<Import, FormatError> {
    if text.len() > limits.paste_bytes {
        return Err(FormatError::TooLarge);
    }
    let mut report = Report::default();
    let Imported { doc, mut cut } = match format {
        Format::Json => {
            let doc = crate::from_json(text, registry, limits)?;
            Imported { doc, cut: Vec::new() }
        }
        Format::Markdown => crate::import_markdown::read(text, registry, ids, limits, &mut report),
        Format::Html => {
            let (read, notes) = crate::html_in::read_html(text, registry, ids, limits);
            for (what, count) in notes.0 {
                let kept = what.starts_with('<')
                    || ["link", "formatting", "table as text"].contains(&what.as_str());
                report.add(what, count, kept);
            }
            read
        }
        Format::PlainText => {
            crate::plain::from_plain_text_with_limits(text, registry, ids, limits)?
        }
    };
    // Blocks of types the registry does not know are kept as unknown
    // blocks; blocks flagged for a limit are named with the cut ones.
    let mut types: BTreeMap<String, usize> = BTreeMap::new();
    for id in doc.flat() {
        let Some(block) = doc.get(id) else { continue };
        if !doc.registry().is_known(&block.kind) {
            *types.entry(block.kind.as_str().to_owned()).or_insert(0) += 1;
        }
        if doc.over_limit(id).is_some() && !cut.contains(&id) {
            cut.push(id);
        }
    }
    for (kind, count) in types {
        report.add(format!("type {kind}"), count, true);
    }
    Ok(Import { doc, cut, unknown: report.into_list() })
}
