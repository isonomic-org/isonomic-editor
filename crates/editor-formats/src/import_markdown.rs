// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Importing Markdown exported from another app. Front matter (a block
//! of `---` lines at the very start) is kept as a code block; what the
//! Markdown reader reads as plain text but another app meant as more,
//! such as HTML, images, wiki links and footnotes, is kept as text and
//! counted in the report.

use std::sync::Arc;

use editor_model::{BlockDraft, IdSource, InlineText, Limits, Op, Registry, kinds};

use crate::fit::{Imported, fit};
use crate::import::Report;

/// The front matter at the start of `text`, without its fences, and
/// the text after it; `None` when it has none. It runs from a first
/// line `---` to the next line `---` or `...`.
fn front_matter(text: &str) -> Option<(&str, &str)> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let body = text.strip_prefix("---\n").or_else(|| text.strip_prefix("---\r\n"))?;
    let mut at = 0;
    for line in body.split_inclusive('\n') {
        let bare = line.trim_end_matches(['\n', '\r']);
        if bare == "---" || bare == "..." {
            let inner = body[..at].trim_end_matches(['\n', '\r']);
            return Some((inner, &body[at + line.len()..]));
        }
        at += line.len();
    }
    None
}

/// Counts, outside code fences, the lines that start with HTML, and
/// the images, wiki links and footnotes.
fn scan(text: &str, report: &mut Report) {
    let (mut html, mut images, mut wiki, mut notes) = (0, 0, 0, 0);
    let mut fenced = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let tag = trimmed.strip_prefix('<').and_then(|rest| rest.chars().next());
        if tag.is_some_and(|c| c.is_ascii_alphabetic() || c == '/' || c == '!') {
            html += 1;
        }
        images += line.matches("![").count();
        wiki += line.matches("[[").count();
        notes += line.matches("[^").count();
    }
    report.add("HTML in Markdown", html, true);
    report.add("image", images, true);
    report.add("wiki link", wiki, true);
    report.add("footnote", notes, true);
}

pub(crate) fn read(
    text: &str,
    registry: Arc<Registry>,
    ids: &mut dyn IdSource,
    limits: Limits,
    report: &mut Report,
) -> Imported {
    let (matter, body) = match front_matter(text) {
        Some((matter, body)) => (Some(matter), body),
        None => (None, text),
    };
    scan(body, report);
    // The caller checked the size of the text.
    let mut read = crate::markdown_in::read(body, registry, ids, limits);
    if let Some(matter) = matter {
        let draft = BlockDraft::new(ids.next_id(), kinds::CODE).text(InlineText::plain(matter));
        let (draft, shortened) = fit(draft, read.doc.limits());
        let id = draft.id;
        // With its language when the limits leave room for it.
        let named = draft.clone().prop("language", "yaml");
        let insert = |block| Op::InsertBlock { parent: None, index: 0, block };
        let added = read.doc.import(&insert(named)).or_else(|_| read.doc.import(&insert(draft)));
        report.add("front matter", 1, added.is_ok());
        if added.is_ok() && shortened {
            read.cut.insert(0, id);
        }
    }
    read
}
