// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dates in text (B29) in the text formats. Markdown writes a date as
//! `@2026-12-09` or `@2026-12-09T14:30` and reads that back as a date
//! where `@` starts a word and the date ends one; a typed `@` before
//! such a date is written escaped, `\@`, so it reads back as text. HTML
//! writes a `time` element with the readable form, and plain text the
//! readable form alone.

use editor_model::{ATOM_CHAR, Atom, Date, InlineText, date_of};

/// The written form of a date in Markdown.
pub(crate) fn markdown_atom(atom: &Atom) -> Option<String> {
    date_of(atom).map(|date| format!("@{}", date.iso()))
}

/// A date at `at` in `source`: `@`, not after a letter or digit, then
/// a date that is not followed by one. Right after another date
/// (`after_date`), as two dates side by side are written, the `@` may
/// follow its digit. Gives it with the bytes it takes, the `@`
/// included.
pub(crate) fn date_at(source: &str, at: usize, after_date: bool) -> Option<(Date, usize)> {
    let rest = source.get(at..)?.strip_prefix('@')?;
    if !after_date && source[..at].ends_with(char::is_alphanumeric) {
        return None;
    }
    let (date, len) = Date::parse_prefix(rest)?;
    let ends = !rest[len..].starts_with(char::is_alphanumeric);
    ends.then_some((date, len + 1))
}

/// Escapes each `@` in written Markdown text that would read back as a
/// date. At a run's edges the next run's text is not known, so an `@`
/// there is escaped as if a date could start or end there.
pub(crate) fn escape_markdown_dates(written: &str) -> String {
    let mut out = String::with_capacity(written.len());
    for (at, ch) in written.char_indices() {
        let start = at == 0 || !written[..at].ends_with(char::is_alphanumeric);
        // A date at the end of the run may be ended by the next one.
        let ends = |len: usize| !written[at + 1 + len..].starts_with(char::is_alphanumeric);
        let date =
            ch == '@' && Date::parse_prefix(&written[at + 1..]).is_some_and(|(_, l)| ends(l));
        if date && start {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// A date as HTML: a `time` element with the readable form.
pub(crate) fn html_atom(atom: &Atom) -> Option<String> {
    let date = date_of(atom)?;
    Some(format!("<time datetime=\"{}\">{}</time>", date.iso(), date.readable()))
}

/// Text as plain text: dates in their readable form, equations as
/// their source, other atoms left out, and each character passed through `each`.
pub(crate) fn plain_inline(text: &InlineText, out: &mut String, each: impl Fn(char) -> char) {
    for (range, run) in text.spans() {
        match &run.atom {
            Some(atom) if let Some(tex) = editor_model::equation_of(atom) => out.push_str(tex),
            Some(atom) => out.extend(date_of(atom).map(|date| date.readable())),
            None => {
                let part = text.text().get(range).unwrap_or_default();
                out.extend(part.chars().filter(|ch| *ch != ATOM_CHAR).map(&each));
            }
        }
    }
}
