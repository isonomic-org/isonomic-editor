// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The marks Markdown writes as a pair of delimiters around their
//! text, and the colors among them. Markdown has no color: a highlight
//! in the default color is `==text==`, and a named highlight or a text
//! color is an inline tag with the color's name, `<mark
//! data-color="blue">text</mark>` and `<span data-color="red">text</span>`,
//! which the reader takes back and other renderers show as plain text.

use editor_model::{DEFAULT_HIGHLIGHT, Marks};

use crate::markdown::address;

/// The longest color name written; a longer one, or one with any
/// character but a lowercase ASCII letter, a digit or `-`, is dropped.
const NAME_MAX: usize = 32;

/// Whether a color's name is written: 1 to 32 lowercase ASCII letters,
/// digits and `-`, so that it needs no escaping inside the tag.
pub(crate) fn is_color_name(name: &str) -> bool {
    (1..=NAME_MAX).contains(&name.len())
        && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A mark written as a pair of delimiters around its text.
#[derive(Clone, PartialEq)]
pub(crate) enum Wrap {
    Link(String),
    Bold,
    Italic,
    Strike,
    Underline,
    /// A highlight with its color's name.
    Highlight(String),
    /// A text color with its name.
    Color(String),
}

impl Wrap {
    /// The wraps a run's marks call for, outermost first. A highlight
    /// whose name is not written is written in the default color; a
    /// text color whose name is not written is dropped.
    pub(crate) fn of(marks: &Marks) -> Vec<Wrap> {
        let mut wraps = Vec::new();
        if let Some(url) = &marks.link {
            wraps.push(Wrap::Link(url.clone()));
        }
        let flags = [
            (marks.bold, Wrap::Bold),
            (marks.italic, Wrap::Italic),
            (marks.strike, Wrap::Strike),
            (marks.underline, Wrap::Underline),
        ];
        wraps.extend(flags.into_iter().filter(|(on, _)| *on).map(|(_, wrap)| wrap));
        if let Some(name) = &marks.highlight {
            let name = if is_color_name(name) { name.as_str() } else { DEFAULT_HIGHLIGHT };
            wraps.push(Wrap::Highlight(name.to_owned()));
        }
        if let Some(name) = marks.color.as_ref().filter(|name| is_color_name(name)) {
            wraps.push(Wrap::Color(name.clone()));
        }
        wraps
    }

    /// The opening delimiter. Italic is `*` and bold `**`, or `_` and
    /// `__` where asterisks would run together.
    pub(crate) fn open(&self, underscore: bool, out: &mut String) {
        match self {
            Wrap::Link(_) => out.push('['),
            Wrap::Bold if underscore => out.push_str("__"),
            Wrap::Bold => out.push_str("**"),
            Wrap::Italic if underscore => out.push('_'),
            Wrap::Italic => out.push('*'),
            Wrap::Strike => out.push_str("~~"),
            Wrap::Underline => out.push_str("<u>"),
            Wrap::Highlight(name) if name == DEFAULT_HIGHLIGHT => out.push_str("=="),
            Wrap::Highlight(name) => tag(MARK, name, out),
            Wrap::Color(name) => tag(SPAN, name, out),
        }
    }

    pub(crate) fn close(&self, underscore: bool, out: &mut String) {
        match self {
            Wrap::Link(url) => {
                out.push_str("](");
                address(url, out);
                out.push(')');
            }
            Wrap::Underline => out.push_str("</u>"),
            Wrap::Highlight(name) if name != DEFAULT_HIGHLIGHT => out.push_str(MARK.close),
            Wrap::Color(_) => out.push_str(SPAN.close),
            other => other.open(underscore, out),
        }
    }
}

/// An inline tag that carries a color's name.
pub(crate) struct Tag {
    /// What comes before the name: `<mark data-color="`.
    pub(crate) open: &'static str,
    pub(crate) close: &'static str,
    /// Whether it is a highlight; otherwise a text color.
    pub(crate) highlight: bool,
}

pub(crate) const MARK: Tag = Tag { open: "<mark data-color=\"", close: "</mark>", highlight: true };
pub(crate) const SPAN: Tag =
    Tag { open: "<span data-color=\"", close: "</span>", highlight: false };

fn tag(tag: Tag, name: &str, out: &mut String) {
    out.push_str(tag.open);
    out.push_str(name);
    out.push_str("\">");
}

/// The color tag `rest` starts with, written exactly as the writer
/// writes it: the tag, its color's name and the length of the opening
/// tag. Anything else is not one, and is read as text.
pub(crate) fn color_tag(rest: &str) -> Option<(Tag, &str, usize)> {
    let tag = [MARK, SPAN].into_iter().find(|tag| rest.starts_with(tag.open))?;
    let after = &rest[tag.open.len()..];
    // A name is short, so the end of the tag is looked for only that
    // far: a run of openers with no end costs no more than their length.
    let near = &after.as_bytes()[..after.len().min(NAME_MAX + 2)];
    let end = near.windows(2).position(|pair| pair == b"\">")?;
    let name = &after[..end];
    is_color_name(name).then_some(())?;
    let len = tag.open.len() + end + 2;
    Some((tag, name, len))
}
