// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading inline Markdown: the marks and links inside one block's text.

use editor_model::{DEFAULT_HIGHLIGHT, InlineText, Mark, Marks};

const DELIMITERS: [(&str, &str, Option<Mark>); 6] = [
    ("**", "**", Some(Mark::Bold)),
    ("__", "__", Some(Mark::Bold)),
    ("~~", "~~", Some(Mark::Strike)),
    ("<u>", "</u>", Some(Mark::Underline)),
    ("*", "*", Some(Mark::Italic)),
    ("_", "_", Some(Mark::Italic)),
];

/// Finds closing delimiters in one stretch of inline Markdown.
///
/// A closer is an occurrence of the closing delimiter that is not
/// escaped by an odd run of backslashes and, for `*`, is not part of
/// `**`. Whether a position is a closer does not depend on where the
/// search starts, so each kind remembers its last search: a kind with
/// no closer after some point is not searched for again, and one found
/// further on is reused until the reading passes it. Each kind is
/// scanned once over the text, which keeps reading about linear even
/// with many delimiters that have no partner.
struct Closers<'s> {
    text: &'s str,
    /// Per kind: where the last search started and what it found.
    memo: Vec<(&'static str, bool, usize, Option<usize>)>,
}

impl<'s> Closers<'s> {
    fn new(text: &'s str) -> Self {
        Self { text, memo: Vec::new() }
    }

    /// The first unescaped `close` after the byte at `after`.
    fn close(&mut self, close: &'static str, after: usize) -> Option<usize> {
        self.find(close, true, after)
    }

    /// The first `close` after the byte at `after`, escaped or not.
    fn plain(&mut self, close: &'static str, after: usize) -> Option<usize> {
        self.find(close, false, after)
    }

    fn find(&mut self, close: &'static str, escapes: bool, after: usize) -> Option<usize> {
        let slot = self.memo.iter().position(|(kind, esc, ..)| *kind == close && *esc == escapes);
        if let Some(slot) = slot {
            let (_, _, start, found) = self.memo[slot];
            if after >= start && found.is_none_or(|at| at > after) {
                return found;
            }
        }
        let found = self.scan(close, escapes, after);
        let entry = (close, escapes, after, found);
        match slot {
            Some(slot) => self.memo[slot] = entry,
            None => self.memo.push(entry),
        }
        found
    }

    /// `after` is on a character boundary.
    fn scan(&self, close: &str, escapes: bool, after: usize) -> Option<usize> {
        let text = self.text;
        let mut from = after;
        loop {
            let rest = text.get(from..)?;
            let Some(found) = rest.find(close) else {
                note_scanned(rest.len());
                return None;
            };
            let at = from + found;
            note_scanned(found + close.len());
            if at == after {
                from = at + 1;
                continue;
            }
            if !escapes {
                return Some(at);
            }
            let escaped = text[..at].bytes().rev().take_while(|b| *b == b'\\').count() % 2 == 1;
            // A `*` touching another unescaped `*` belongs to a `**`,
            // whichever side it is on, so it never closes italic; but
            // the first of a run of three or more may (`*a***b**`).
            let after_star = text[..at].ends_with('*')
                && text[..at - 1].bytes().rev().take_while(|b| *b == b'\\').count() % 2 == 0;
            let doubled = close == "*"
                && (after_star || text[at..].starts_with("**"))
                && (after_star || !run_of_three(&text[at..]));
            // An underscore before a letter or digit is inside a word.
            let in_word = close.starts_with('_')
                && text[at + close.len()..].starts_with(char::is_alphanumeric);
            if !escaped && !doubled && !in_word {
                return Some(at);
            }
            // Every closing delimiter starts with an ASCII byte.
            from = at + 1;
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Bytes looked at by every search for a closer, for the tests.
    pub(crate) static SCANNED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn note_scanned(_bytes: usize) {
    #[cfg(test)]
    SCANNED.with(|scanned| scanned.set(scanned.get() + _bytes));
}

/// Whether `text` starts with a run of three or more asterisks.
fn run_of_three(text: &str) -> bool {
    text.starts_with("***")
}

/// How many unescaped asterisks `text` holds, and how many pairs of
/// them stand next to each other (`**`).
fn stars(text: &str) -> (usize, usize) {
    let (mut single, mut double, mut run) = (0, 0, 0);
    let mut bytes = text.bytes();
    while let Some(byte) = bytes.next() {
        if byte == b'*' {
            run += 1;
            continue;
        }
        (single, double, run) = (single + run, double + run / 2, 0);
        if byte == b'\\' {
            bytes.next();
        }
    }
    (single + run, double + run / 2)
}

/// Where the closing delimiter of a mark opened at `inner` ends what it
/// marks, and whether the mark is read there at all. A run of three or
/// more asterisks closes the marks still open inside first: bold takes
/// the run's second and third when an italic inside is open
/// (`**a *b***`), italic its third when a bold inside is (`*a **b***`),
/// and what is left of the run opens what follows (`*a **b*****c**`).
/// Bold opened by such a run is read as italic around bold when what it
/// would mark leaves an italic open (`***a** b*`).
fn emphasis_end(source: &str, open: &str, inner: usize, end: usize) -> Option<usize> {
    let (single, double) = stars(&source[inner..end]);
    match open {
        "**" if run_of_three(&source[end..]) && single % 2 == 1 => Some(end + 1),
        "**" if run_of_three(&source[inner - 2..]) && single % 2 == 1 => None,
        "*" if run_of_three(&source[end..]) && double % 2 == 1 => Some(end + 2),
        _ => Some(end),
    }
}

/// Parses inline Markdown. A delimiter with no partner is literal.
pub(crate) fn parse_inline(source: &str, marks: &Marks, out: &mut InlineText) {
    let mut plain = String::new();
    let mut closers = Closers::new(source);
    let mut rest = source;
    let flush = |plain: &mut String, out: &mut InlineText| {
        out.append(&InlineText::styled(plain, marks.clone()));
        plain.clear();
    };
    'scan: while let Some(ch) = rest.chars().next() {
        let at = source.len() - rest.len();
        if ch == '\\' {
            let mut chars = rest.chars();
            chars.next();
            match chars.next() {
                Some(next) if next.is_ascii_punctuation() => plain.push(next),
                Some(next) => plain.extend(['\\', next]),
                None => plain.push('\\'),
            }
            rest = chars.as_str();
            continue;
        }
        if ch == '`'
            && let Some(end) = closers.plain("`", at)
        {
            flush(&mut plain, out);
            let code = &source[at + 1..end];
            out.append(&InlineText::styled(code, marks.clone().with(Mark::Code)));
            rest = &source[end + 1..];
            continue;
        }
        if ch == '['
            && let Some(mid) = closers.close("](", at)
            && let Some(end) = closers.plain(")", mid + 1)
        {
            flush(&mut plain, out);
            let url = source[mid + 2..end].replace("%29", ")");
            parse_inline(&source[at + 1..mid], &marks.clone().with(Mark::Link(url)), out);
            rest = &source[end + 1..];
            continue;
        }
        if rest.starts_with("==")
            && let Some(end) = closers.close("==", at + 2)
        {
            flush(&mut plain, out);
            let mark = Mark::Highlight(DEFAULT_HIGHLIGHT.into());
            parse_inline(&source[at + 2..end], &marks.clone().with(mark), out);
            rest = &source[end + 2..];
            continue;
        }
        // An underscore after a letter or digit is inside a word.
        let in_word = source[..at].ends_with(char::is_alphanumeric);
        for (open, close, mark) in &DELIMITERS {
            let inner = at + open.len();
            if rest.starts_with(open)
                && !(in_word && open.starts_with('_'))
                && !source[inner..].starts_with(char::is_whitespace)
                && let Some(end) = closers.close(close, inner)
                && let Some(end) = emphasis_end(source, open, inner, end)
                && let Some(mark) = mark
            {
                flush(&mut plain, out);
                parse_inline(&source[inner..end], &marks.clone().with(mark.clone()), out);
                rest = &source[end + close.len()..];
                continue 'scan;
            }
        }
        plain.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    flush(&mut plain, out);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bytes searched for closers while reading `source` inline.
    fn work(source: &str) -> (usize, InlineText) {
        SCANNED.with(|scanned| scanned.set(0));
        let mut out = InlineText::new();
        parse_inline(source, &Marks::default(), &mut out);
        (SCANNED.with(std::cell::Cell::get), out)
    }

    #[test]
    fn delimiters_without_a_partner_are_searched_for_once() {
        let units = ["[ ", "[a", "<u>a ", "a<u>", "[a](b ", "[a]("];
        for unit in units {
            for count in [1_000, 4_000] {
                let source = format!("x{}", unit.repeat(count));
                let (scanned, out) = work(&source);
                assert!(scanned <= 4 * source.len(), "{unit:?} x {count}: {scanned} bytes");
                assert!(out.text() == source, "{unit:?} is literal");
            }
        }
    }

    #[test]
    fn many_marked_spans_are_read_in_one_pass() {
        let units = ["*a*b", "**a**b", "[a](b)c", "<u>a</u>b", "==a==b", "`a`b", "*a **b** c* "];
        for unit in units {
            let source = unit.repeat(4_000);
            let (scanned, out) = work(&source);
            assert!(scanned <= 4 * source.len(), "{unit:?}: {scanned} bytes");
            assert!(out.runs().len() >= 4_000, "{unit:?} is marked");
        }
    }

    #[test]
    fn a_closer_does_not_depend_on_where_the_search_starts() {
        let read = |source: &str| {
            let mut out = InlineText::new();
            parse_inline(source, &Marks::default(), &mut out);
            out
        };
        // A bold star, as the writer writes it.
        let bold = read("**\\***");
        assert_eq!(bold.text(), "*");
        assert!(bold.runs()[0].marks.bold);
        // An escaped closer is skipped and a later one is used.
        let italic = read("*a\\*b*");
        assert_eq!(italic.text(), "a*b");
        assert!(italic.runs()[0].marks.italic);
        // A closer right after a character of several bytes.
        let text = read("a**\u{1f469}**==\u{e9}==");
        assert_eq!(text.text(), "a\u{1f469}\u{e9}");
        assert!(text.runs()[1].marks.bold && text.runs()[2].marks.highlight.is_some());
        // Two openers of one kind with one closer: the first one pairs.
        let text = read("<u>a <u>b</u>");
        assert_eq!(text.text(), "a <u>b");
    }
}
