// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading inline Markdown: the marks and links inside one block's text.

use std::collections::BTreeMap;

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
    /// Runs of backticks by length: where each starts, in order, and
    /// how many of them the reading has passed. Found on first use.
    ticks: Option<BTreeMap<usize, (Vec<usize>, usize)>>,
    /// The code spans, as byte ranges in order, which a closer of a
    /// mark is never inside. Found on first use.
    spans: Option<Vec<(usize, usize)>>,
}

impl<'s> Closers<'s> {
    fn new(text: &'s str) -> Self {
        Self { text, memo: Vec::new(), ticks: None, spans: None }
    }

    /// Where the first run of exactly `len` backticks after the byte at
    /// `after` starts. The reading moves forward only, so each run is
    /// passed once.
    fn ticks(&mut self, len: usize, after: usize) -> Option<usize> {
        let text = self.text;
        let runs = self.ticks.get_or_insert_with(|| {
            note_scanned(text.len());
            let mut runs: BTreeMap<usize, (Vec<usize>, usize)> = BTreeMap::new();
            let bytes = text.as_bytes();
            let mut at = 0;
            while at < bytes.len() {
                let run = bytes[at..].iter().take_while(|b| **b == b'`').count();
                if run > 0 {
                    runs.entry(run).or_default().0.push(at);
                }
                at += run.max(1);
            }
            runs
        });
        let (starts, passed) = runs.get_mut(&len)?;
        while starts.get(*passed).is_some_and(|&at| at <= after) {
            *passed += 1;
        }
        starts.get(*passed).copied()
    }

    /// The first unescaped `close` after the byte at `after`.
    fn close(&mut self, close: &'static str, after: usize) -> Option<usize> {
        self.find(close, true, after)
    }

    fn find(&mut self, close: &'static str, escapes: bool, after: usize) -> Option<usize> {
        let slot = self.memo.iter().position(|(kind, esc, ..)| *kind == close && *esc == escapes);
        if let Some(slot) = slot {
            let (_, _, start, found) = self.memo[slot];
            if after >= start && found.is_none_or(|at| at > after) {
                return found;
            }
        }
        if self.spans.is_none() && marks_text(close) {
            self.spans = Some(code_spans(self.text));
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
            // Code spans bind first: a mark's closer inside one is code.
            let inside = self.spans.as_ref().filter(|_| marks_text(close)).and_then(|spans| {
                let (start, end) = *spans.get(spans.partition_point(|(_, end)| *end <= at))?;
                (start < at).then_some(end)
            });
            if let Some(end) = inside {
                from = end;
                continue;
            }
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

/// Whether `close` ends a mark around text, as opposed to a link's
/// text or address, which are found before code spans are.
fn marks_text(close: &str) -> bool {
    !matches!(close, "](" | ")" | ">")
}

/// The code spans of `text` as the reader finds them: from a run of
/// backticks not escaped to the next run of exactly as many, with a run
/// that has no partner left as text. Linear in the text.
fn code_spans(text: &str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut runs: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    let mut at = 0;
    while at < bytes.len() {
        let run = bytes[at..].iter().take_while(|b| **b == b'`').count();
        if run > 0 {
            runs.entry(run).or_default().push(at);
        }
        at += run.max(1);
    }
    let mut spans = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 2,
            b'`' => {
                let len = bytes[at..].iter().take_while(|b| **b == b'`').count();
                let partner = runs.get(&len).and_then(|starts| {
                    starts.get(starts.partition_point(|start| *start <= at)).copied()
                });
                match partner {
                    Some(end) => {
                        spans.push((at, end + len));
                        at = end + len;
                    }
                    None => at += len,
                }
            }
            _ => at += 1,
        }
    }
    spans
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

/// A link's address, which starts at byte `start`, and the byte after
/// the `)` that ends it. An address in angle brackets, `(<a b>)`, may
/// hold spaces and parentheses; one without ends at the first `)` that
/// is not escaped. A backslash before ASCII punctuation in either form
/// is an escape; no other text in the address is decoded.
fn address(closers: &mut Closers, start: usize) -> Option<(String, usize)> {
    let source = closers.text;
    if source[start..].starts_with('<')
        && let Some(end) = closers.close(">", start)
        && source[end + 1..].starts_with(')')
    {
        return Some((unescape(&source[start + 1..end]), end + 2));
    }
    let end = closers.close(")", start - 1)?;
    Some((unescape(&source[start..end]), end + 1))
}

/// `text` with each backslash before ASCII punctuation taken out.
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match chars.peek() {
            Some(next) if ch == '\\' && next.is_ascii_punctuation() => {
                out.push(*next);
                chars.next();
            }
            _ => out.push(ch),
        }
    }
    out
}

/// Whether `text` starts with a run of three or more asterisks.
fn run_of_three(text: &str) -> bool {
    text.starts_with("***")
}

/// How many unescaped asterisks `text` holds outside code spans, and
/// how many pairs of them stand next to each other (`**`). `text`
/// starts at byte `base` of the text whose code spans are `spans`.
fn stars(text: &str, base: usize, spans: &[(usize, usize)]) -> (usize, usize) {
    let (mut single, mut double, mut run) = (0, 0, 0);
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        at += 1;
        if byte == b'*' {
            run += 1;
            continue;
        }
        (single, double, run) = (single + run, double + run / 2, 0);
        if byte == b'\\' {
            at += 1;
        } else if byte == b'`' {
            // Asterisks in a code span are code, not delimiters.
            let found = spans.binary_search_by_key(&(base + at - 1), |(start, _)| *start);
            if let Ok(index) = found {
                at = spans[index].1.saturating_sub(base).max(at);
            }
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
fn emphasis_end(closers: &Closers, open: &str, inner: usize, end: usize) -> Option<usize> {
    let source = closers.text;
    let spans = closers.spans.as_deref().unwrap_or_default();
    let (single, double) = stars(&source[inner..end], inner, spans);
    match open {
        "**" if run_of_three(&source[end..]) && single % 2 == 1 => Some(end + 1),
        "**" if run_of_three(&source[inner - 2..]) && single % 2 == 1 => None,
        "*" if run_of_three(&source[end..]) && double % 2 == 1 => Some(end + 2),
        _ => Some(end),
    }
}

/// Parses inline Markdown. A delimiter with no partner is literal.
/// An inline equation at `at`: a dollar sign, a code span, and a dollar
/// sign right after it. Gives its source and where it ends.
fn equation_span<'s>(
    closers: &mut Closers,
    source: &'s str,
    at: usize,
) -> Option<(&'s str, usize)> {
    let open = at + 1;
    let len = source[open..].bytes().take_while(|b| *b == b'`').count();
    let end = closers.ticks(len, open)?;
    let after = end + len;
    if !source[after..].starts_with('$') {
        return None;
    }
    let code = &source[open + len..end];
    let padded = code.len() >= 2
        && code.starts_with(' ')
        && code.ends_with(' ')
        && !code.bytes().all(|b| b == b' ');
    let code = if padded { &code[1..code.len() - 1] } else { code };
    Some((code, after + 1))
}

pub(crate) fn parse_inline(source: &str, marks: &Marks, out: &mut InlineText) {
    let mut plain = String::new();
    let mut closers = Closers::new(source);
    let mut rest = source;
    // Where the last date read ended, for one that follows it at once.
    let mut date_end = None;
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
        if ch == '$'
            && rest[1..].starts_with('`')
            && let Some((tex, end)) = equation_span(&mut closers, source, at)
        {
            flush(&mut plain, out);
            out.append(&InlineText::atom(editor_model::equation_atom(tex), marks.clone()));
            rest = &source[end..];
            continue;
        }
        if ch == '`' {
            // A code span runs to the next run of as many backticks;
            // a run with no partner is text.
            let len = rest.bytes().take_while(|b| *b == b'`').count();
            let Some(end) = closers.ticks(len, at) else {
                plain.push_str(&rest[..len]);
                rest = &rest[len..];
                continue;
            };
            flush(&mut plain, out);
            let code = &source[at + len..end];
            // One space at each end is padding, unless all is spaces.
            let padded = code.len() >= 2
                && code.starts_with(' ')
                && code.ends_with(' ')
                && !code.bytes().all(|b| b == b' ');
            let code = if padded { &code[1..code.len() - 1] } else { code };
            out.append(&InlineText::styled(code, marks.clone().with(Mark::Code)));
            rest = &source[end + len..];
            continue;
        }
        if ch == '['
            && let Some(mid) = closers.close("](", at)
            && let Some((url, end)) = address(&mut closers, mid + 2)
        {
            flush(&mut plain, out);
            parse_inline(&source[at + 1..mid], &marks.clone().with(Mark::Link(url)), out);
            rest = &source[end..];
            continue;
        }
        if ch == '<'
            && let Some((tag, name, len)) = crate::markdown_wrap::color_tag(rest)
            && let Some(end) = closers.close(tag.close, at + len)
        {
            flush(&mut plain, out);
            let name = name.to_owned();
            let mark = if tag.highlight { Mark::Highlight(name) } else { Mark::Color(name) };
            parse_inline(&source[at + len..end], &marks.clone().with(mark), out);
            rest = &source[end + tag.close.len()..];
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
                && let Some(end) = emphasis_end(&closers, open, inner, end)
                && let Some(mark) = mark
            {
                flush(&mut plain, out);
                parse_inline(&source[inner..end], &marks.clone().with(mark.clone()), out);
                rest = &source[end + close.len()..];
                continue 'scan;
            }
        }
        if ch == '@'
            && let Some((date, len)) = crate::dates::date_at(source, at, date_end == Some(at))
        {
            date_end = Some(at + len);
            flush(&mut plain, out);
            out.append(&InlineText::atom(editor_model::date_atom(date), marks.clone()));
            rest = &source[at + len..];
            continue;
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
        let units = [
            "[ ",
            "[a",
            "<u>a ",
            "a<u>",
            "[a](b ",
            "[a](",
            "<span data-color=\"red\">a ",
            "<span data-color=\"",
            "<span data-color=\"a",
        ];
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
    fn backtick_runs_without_a_partner_are_searched_for_once() {
        // Runs of every length from 3 to 300, none with a partner, then
        // many short spans.
        let mut source: String = (3..=300).map(|len| "`".repeat(len) + "a").collect();
        source.push_str(&"``b``c".repeat(2_000));
        let (scanned, out) = work(&source);
        assert!(scanned <= 4 * source.len(), "{scanned} bytes");
        assert!(out.runs().len() >= 2_000);
        assert!(out.text().starts_with("```a````a"));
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
