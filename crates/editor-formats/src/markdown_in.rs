// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use editor_model::{
    BlockDraft, BlockId, DEFAULT_HIGHLIGHT, Document, IdSource, InlineText, Limits, Mark, Marks,
    Op, PropValue, Registry, kinds,
};
use serde_json::Value;

use crate::FormatError;
use crate::fit::{Imported, fit};
use crate::json::draft_from;
use crate::markdown::FENCE_TAG;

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
            // whichever side it is on, so it never closes italic.
            let doubled = close == "*"
                && (text[at..].starts_with("**")
                    || (text[..at].ends_with('*')
                        && text[..at - 1].bytes().rev().take_while(|b| *b == b'\\').count() % 2
                            == 0));
            if !escaped && !doubled {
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
        for (open, close, mark) in &DELIMITERS {
            let inner = at + open.len();
            if rest.starts_with(open)
                && !source[inner..].starts_with(char::is_whitespace)
                && let Some(end) = closers.close(close, inner)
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

fn rich(source: &str) -> InlineText {
    let mut out = InlineText::new();
    parse_inline(source.trim(), &Marks::default(), &mut out);
    out
}

/// A paragraph's lines as one text. A line that ends in a backslash
/// that is not escaped, or in two spaces, ends in a line break, and the
/// line after it keeps the spaces it starts with. Any other line end
/// reads as one space, with the spaces around it dropped.
fn join_lines(lines: &[&str]) -> String {
    let mut out = String::new();
    let mut hard = false;
    for (index, line) in lines.iter().enumerate() {
        let line = if hard { line } else { line.trim_start() };
        let body = line.trim_end();
        let slashes = body.bytes().rev().take_while(|b| *b == b'\\').count();
        hard = slashes % 2 == 1 || line.ends_with("  ");
        if index + 1 == lines.len() {
            out.push_str(body);
        } else if slashes % 2 == 1 {
            out.push_str(&body[..body.len() - 1]);
            out.push('\n');
        } else {
            out.push_str(body);
            out.push(if hard { '\n' } else { ' ' });
        }
    }
    out
}

/// What follows `prefix` at the start of `body`, when it is followed by
/// a space or by nothing: a bare marker is an item with no text.
fn after_marker<'a>(body: &'a str, prefix: &str) -> Option<&'a str> {
    let rest = body.strip_prefix(prefix)?;
    if rest.is_empty() { Some(rest) } else { rest.strip_prefix(' ') }
}

/// A list line: its indent, its block type, a checkbox state and the
/// item text. A marker with nothing after it, as the writer leaves an
/// empty item at the end of a document, is an empty item.
fn list_item(line: &str) -> Option<(usize, &'static str, Option<bool>, &str)> {
    let body = line.trim_start_matches(' ');
    let indent = line.len() - body.len();
    let body = body.trim_end();
    for (prefix, checked) in [("- [ ]", false), ("- [x]", true), ("- [X]", true)] {
        if let Some(text) = after_marker(body, prefix) {
            return Some((indent, kinds::TODO, Some(checked), text));
        }
    }
    for bullet in ["-", "*", "+"] {
        if let Some(text) = after_marker(body, bullet) {
            return Some((indent, kinds::BULLETED, None, text));
        }
    }
    let digits = body.bytes().take_while(u8::is_ascii_digit).count();
    let text = after_marker(body.get(digits..)?, ".")?;
    (digits > 0 && digits < 10).then_some((indent, kinds::NUMBERED, None, text))
}

fn children(value: &Value) -> impl Iterator<Item = &Value> {
    value.get("children").and_then(Value::as_array).into_iter().flatten()
}

/// Whether `value` and every block under it can be read as a block.
fn readable(value: &Value) -> bool {
    draft_from(value).is_ok() && children(value).all(readable)
}

/// `line` without the whitespace before it, up to `pad` bytes of it.
/// Code text is never removed.
fn dedent(line: &str, pad: usize) -> &str {
    let mut cut = 0;
    for ch in line.chars() {
        if !ch.is_whitespace() || cut + ch.len_utf8() > pad {
            break;
        }
        cut += ch.len_utf8();
    }
    &line[cut..]
}

struct Reader<'a> {
    doc: Document,
    ids: &'a mut dyn IdSource,
    /// Open list items: (indent, block).
    lists: Vec<(usize, BlockId)>,
    cut: Vec<BlockId>,
}

impl Reader<'_> {
    /// An ID from the source that no block in the document has. A
    /// tagged fence keeps the ID written in it, which the source may
    /// produce later; such IDs are skipped, so no block is refused.
    /// The source is asked at most once more than there are blocks,
    /// which finds a free ID when it never repeats one.
    fn fresh(&mut self) -> BlockId {
        let mut id = self.ids.next_id();
        for _ in 0..self.doc.len() {
            if !self.doc.contains(id) {
                break;
            }
            id = self.ids.next_id();
        }
        id
    }

    fn add(&mut self, parent: Option<BlockId>, block: BlockDraft) -> Option<BlockId> {
        let id = block.id;
        let index = self.doc.children(parent).len();
        let (block, shortened) = fit(block, self.doc.limits());
        self.doc.apply(&Op::InsertBlock { parent, index, block }).ok()?;
        if shortened {
            self.cut.push(id);
        }
        Some(id)
    }

    fn top(&mut self, kind: &str, text: InlineText) -> Option<BlockId> {
        self.lists.clear();
        let draft = BlockDraft::new(self.fresh(), kind).text(text);
        self.add(None, draft)
    }

    fn fenced(&mut self, info: &str, body: &str) {
        self.lists.clear();
        // A tagged fence that does not hold a readable block stays as
        // a code block with its info string, so nothing is lost.
        if info.starts_with(FENCE_TAG)
            && let Ok(value) = serde_json::from_str::<Value>(body)
            && readable(&value)
            && self.embedded(None, &value).is_some()
        {
            return;
        }
        let mut draft = BlockDraft::new(self.fresh(), kinds::CODE).text(InlineText::plain(body));
        if !info.is_empty() {
            draft = draft.prop("language", info);
        }
        self.add(None, draft);
    }

    /// A block carried as canonical JSON. It keeps its ID unless that
    /// ID is already taken. Its ID, or `None` when it was not added.
    fn embedded(&mut self, parent: Option<BlockId>, value: &Value) -> Option<BlockId> {
        let mut draft = draft_from(value).ok()?;
        if self.doc.contains(draft.id) {
            draft.id = self.fresh();
        }
        let id = self.add(parent, draft)?;
        for child in children(value) {
            self.embedded(Some(id), child);
        }
        Some(id)
    }
}

/// Reads Markdown into a document. Any text is accepted; what is not
/// recognized becomes paragraphs. Held to the default limits, with no
/// size check; [`from_markdown_with_limits`] takes the caller's.
pub fn from_markdown(text: &str, registry: Arc<Registry>, ids: &mut dyn IdSource) -> Document {
    read(text, registry, ids, Limits::default()).doc
}

/// Reads Markdown as [`from_markdown`] does, held to `limits`: input
/// longer than `limits.paste_bytes` is refused, and the result names
/// the blocks whose text was cut to the text limit.
pub fn from_markdown_with_limits(
    text: &str,
    registry: Arc<Registry>,
    ids: &mut dyn IdSource,
    limits: Limits,
) -> Result<Imported, FormatError> {
    if text.len() > limits.paste_bytes {
        return Err(FormatError::TooLarge);
    }
    Ok(read(text, registry, ids, limits))
}

fn read(text: &str, registry: Arc<Registry>, ids: &mut dyn IdSource, limits: Limits) -> Imported {
    let doc = Document::with_limits(registry, limits);
    let mut reader = Reader { doc, ids, lists: Vec::new(), cut: Vec::new() };
    let mut paragraph: Vec<&str> = Vec::new();
    let mut quote: Vec<&str> = Vec::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        let quoted = trimmed.strip_prefix('>').map(|rest| rest.strip_prefix(' ').unwrap_or(rest));
        if quoted.is_none() && !quote.is_empty() {
            reader.top(kinds::QUOTE, rich(&quote.join("\n")));
            quote.clear();
        }
        let continues = !trimmed.is_empty()
            && quoted.is_none()
            && !trimmed.starts_with('#')
            && !trimmed.starts_with("```")
            && list_item(line).is_none();
        if !continues && !paragraph.is_empty() {
            reader.top(kinds::PARAGRAPH, rich(&join_lines(&paragraph)));
            paragraph.clear();
        }
        if let Some(rest) = quoted {
            quote.push(rest);
        } else if trimmed.starts_with("```") {
            let ticks = trimmed.bytes().take_while(|b| *b == b'`').count();
            let (fence, info) = trimmed.split_at(ticks);
            let pad = line.len() - line.trim_start().len();
            let mut body: Vec<&str> = Vec::new();
            for inner in lines.by_ref() {
                if inner.trim() == fence {
                    break;
                }
                body.push(dedent(inner, pad));
            }
            reader.fenced(info.trim(), &body.join("\n"));
        } else if matches!(trimmed, "---" | "***" | "___") {
            reader.top(kinds::DIVIDER, InlineText::new());
        } else if let Some((indent, kind, checked, item)) = list_item(line) {
            while reader.lists.last().is_some_and(|(open, _)| *open >= indent) {
                reader.lists.pop();
            }
            let parent = reader.lists.last().map(|(_, id)| *id);
            let mut draft = BlockDraft::new(reader.fresh(), kind).text(rich(item));
            if let Some(checked) = checked {
                draft = draft.prop("checked", PropValue::Bool(checked));
            }
            if let Some(id) = reader.add(parent, draft) {
                reader.lists.push((indent, id));
            }
        } else if trimmed.starts_with('#') {
            let level = trimmed.bytes().take_while(|b| *b == b'#').count();
            // A heading with no text is written as its marker alone.
            match after_marker(trimmed, &trimmed[..level]) {
                Some(title) => {
                    let draft = BlockDraft::new(reader.fresh(), kinds::HEADING)
                        .text(rich(title))
                        .prop("level", PropValue::Int(level.min(3) as i64));
                    reader.lists.clear();
                    reader.add(None, draft);
                }
                None => paragraph.push(trimmed),
            }
        } else if !trimmed.is_empty() {
            paragraph.push(line);
        }
    }
    if !quote.is_empty() {
        reader.top(kinds::QUOTE, rich(&quote.join("\n")));
    }
    if !paragraph.is_empty() {
        reader.top(kinds::PARAGRAPH, rich(&join_lines(&paragraph)));
    }
    Imported { doc: reader.doc, cut: reader.cut }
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
