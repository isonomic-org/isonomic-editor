// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The HTML import allow-list: which elements mean what.

use editor_model::{DEFAULT_HIGHLIGHT, Mark};

use crate::html::safe_link;
use crate::html_tokens::Token;

/// Elements dropped with everything inside them.
pub(crate) const DROPPED: [&str; 10] = [
    "head", "iframe", "object", "template", "applet", "frameset", "noembed", "svg", "math",
    "select",
];

/// Block-level elements with no block of their own: they separate
/// text, nothing more.
pub(crate) const BREAKS: [&str; 26] = [
    "div",
    "section",
    "article",
    "header",
    "footer",
    "main",
    "nav",
    "aside",
    "figure",
    "figcaption",
    "table",
    "thead",
    "tbody",
    "tfoot",
    "tr",
    "td",
    "th",
    "caption",
    "dl",
    "dt",
    "dd",
    "address",
    "details",
    "summary",
    "form",
    "fieldset",
];

/// Elements that never have content.
pub(crate) const VOID: [&str; 14] = [
    "br", "hr", "input", "img", "meta", "link", "wbr", "area", "base", "col", "embed", "param",
    "source", "track",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Owner {
    Paragraph,
    Heading(i64),
    Quote,
}

/// What an open element means for the document.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    /// Unwrapped, or a mark (carried in `Open::marks`).
    Inline,
    List(&'static str),
    Item,
    Text(Owner),
    Pre,
    /// A block-level element outside any text block.
    Break,
    /// A block-level element inside a text block: a line or space.
    Gap,
}

pub(crate) fn language(class: Option<String>) -> Option<String> {
    let class = class?;
    let word = class
        .split_ascii_whitespace()
        .find_map(|word| word.strip_prefix("language-").or_else(|| word.strip_prefix("lang-")))?;
    let clean: String = word
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || "+#-_.".contains(*ch))
        .take(64)
        .collect();
    (!clean.is_empty()).then_some(clean)
}

pub(crate) fn mark_for(name: &str, token: &Token) -> Option<Mark> {
    Some(match name {
        "strong" | "b" => Mark::Bold,
        "em" | "i" => Mark::Italic,
        "u" => Mark::Underline,
        "s" | "del" | "strike" => Mark::Strike,
        "code" => Mark::Code,
        "mark" => Mark::Highlight(DEFAULT_HIGHLIGHT.into()),
        "a" => Mark::Link(
            token
                .attr("href")
                .map(|url| url.trim().to_owned())
                .filter(|url| safe_link(&url.to_ascii_lowercase()))?,
        ),
        _ => return None,
    })
}
