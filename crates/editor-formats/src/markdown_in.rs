// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use editor_model::{
    BlockDraft, BlockId, Document, IdSource, InlineText, Limits, Marks, Op, PropValue, Registry,
    kinds,
};
use serde_json::Value;

use crate::FormatError;
use crate::fit::{Imported, fit};
use crate::json::draft_from;
use crate::markdown::FENCE_TAG;
use crate::markdown_inline::parse_inline;

fn rich(source: &str) -> InlineText {
    let mut out = InlineText::new();
    parse_inline(source.trim(), &Marks::default(), &mut out);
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

/// Whether a line opens a fenced block: three or more backticks and an
/// info string with no backtick in it. A line such as ``` ``` `` ``` ```
/// is a code span in a paragraph.
fn opens_fence(trimmed: &str) -> bool {
    trimmed.starts_with("```") && !trimmed.trim_start_matches('`').contains('`')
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
            && !opens_fence(trimmed)
            && list_item(line).is_none();
        if !continues && !paragraph.is_empty() {
            reader.top(kinds::PARAGRAPH, rich(&paragraph.join(" ")));
            paragraph.clear();
        }
        if let Some(rest) = quoted {
            quote.push(rest);
        } else if opens_fence(trimmed) {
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
            paragraph.push(trimmed);
        }
    }
    if !quote.is_empty() {
        reader.top(kinds::QUOTE, rich(&quote.join("\n")));
    }
    if !paragraph.is_empty() {
        reader.top(kinds::PARAGRAPH, rich(&paragraph.join(" ")));
    }
    Imported { doc: reader.doc, cut: reader.cut }
}
