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
use crate::json::{block_draft, draft_from};
use crate::markdown::{EMPTY_PARAGRAPH, FENCE_TAG};
use crate::markdown_inline::parse_inline;
use crate::markdown_lines::{after_marker, is_divider, list_item};

fn rich(source: &str) -> InlineText {
    let mut out = InlineText::new();
    parse_inline(source.trim_ascii(), &Marks::default(), &mut out);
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
        let line = if hard { line } else { line.trim_ascii_start() };
        let body = line.trim_ascii_end();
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

/// A heading line, without the whitespace around it: its level and
/// its text. Only a run of `#` followed by a space or by nothing is a
/// heading, as for the input rules; `#tag` and `#` with a tab are not.
fn heading(trimmed: &str) -> Option<(usize, &str)> {
    let level = trimmed.bytes().take_while(|b| *b == b'#').count();
    if level == 0 {
        return None;
    }
    after_marker(trimmed, &trimmed[..level]).map(|title| (level, title))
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
pub(crate) fn dedent(line: &str, pad: usize) -> &str {
    let mut cut = 0;
    for ch in line.chars() {
        if !ch.is_whitespace() || cut + ch.len_utf8() > pad {
            break;
        }
        cut += ch.len_utf8();
    }
    &line[cut..]
}

pub(crate) struct Reader<'a> {
    pub(crate) doc: Document,
    pub(crate) ids: &'a mut dyn IdSource,
    /// Open list items: (indent, block).
    pub(crate) lists: Vec<(usize, BlockId)>,
    pub(crate) cut: Vec<BlockId>,
}

impl Reader<'_> {
    /// An ID from the source that no block in the document has. A
    /// tagged fence keeps the ID written in it, which the source may
    /// produce later; such IDs are skipped, so no block is refused.
    /// The source is asked at most once more than there are blocks,
    /// which finds a free ID when it never repeats one.
    pub(crate) fn fresh(&mut self) -> BlockId {
        let mut id = self.ids.next_id();
        for _ in 0..self.doc.len() {
            if !self.doc.contains(id) {
                break;
            }
            id = self.ids.next_id();
        }
        id
    }

    pub(crate) fn add(&mut self, parent: Option<BlockId>, block: BlockDraft) -> Option<BlockId> {
        let id = block.id;
        let index = self.doc.children(parent).len();
        let (block, shortened) = fit(block, self.doc.limits());
        self.doc.import(&Op::InsertBlock { parent, index, block }).ok()?;
        // A block flagged now came in without a value nested too deep.
        if shortened || self.doc.over_limit(id).is_some() {
            self.cut.push(id);
        }
        Some(id)
    }

    fn top(&mut self, kind: &str, text: InlineText) -> Option<BlockId> {
        self.lists.clear();
        let draft = BlockDraft::new(self.fresh(), kind).text(text);
        self.add(None, draft)
    }

    /// A fenced block, nested under the open list item it is indented
    /// past.
    fn fenced(&mut self, indent: usize, info: &str, body: &str) {
        let parent = self.nest(indent);
        // A tagged fence that does not hold a readable block stays as
        // a code block with its info string, so nothing is lost.
        if info.starts_with(FENCE_TAG)
            && let Ok(value) = crate::json::parse(body, self.doc.limits())
            && readable(&value)
            && self.embedded(parent, &value).is_some()
        {
            return;
        }
        let math = info == "math"
            && self.doc.registry().is_known(&editor_model::BlockKind::new(kinds::EQUATION));
        if math {
            let draft =
                BlockDraft::new(self.fresh(), kinds::EQUATION).text(InlineText::plain(body));
            self.add(parent, draft);
            return;
        }
        let mut draft = BlockDraft::new(self.fresh(), kinds::CODE).text(InlineText::plain(body));
        if !info.is_empty() {
            draft = draft.prop("language", info);
        }
        self.add(parent, draft);
    }

    /// A block carried as canonical JSON. It keeps its ID unless that
    /// ID is already taken. Its ID, or `None` when it was not added.
    fn embedded(&mut self, parent: Option<BlockId>, value: &Value) -> Option<BlockId> {
        let mut draft = block_draft(value, &self.doc).ok()?;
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

pub(crate) fn read(
    text: &str,
    registry: Arc<Registry>,
    ids: &mut dyn IdSource,
    limits: Limits,
) -> Imported {
    let doc = Document::with_limits(registry, limits);
    let mut reader = Reader { doc, ids, lists: Vec::new(), cut: Vec::new() };
    let mut paragraph: Vec<&str> = Vec::new();
    let mut quote: Vec<&str> = Vec::new();
    let tables = reader.reads_tables();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        // Only ASCII whitespace is indent. Any other space, such as a
        // non-breaking one, is text, so a marker after it is text too.
        let trimmed = line.trim_ascii();
        let quoted = trimmed.strip_prefix('>').map(|rest| rest.strip_prefix(' ').unwrap_or(rest));
        if quoted.is_none() && !quote.is_empty() {
            reader.top(kinds::QUOTE, rich(&quote.join("\n")));
            quote.clear();
        }
        // A pipe table runs to the first line that is blank or holds no
        // pipe.
        if tables
            && quoted.is_none()
            && list_item(line).is_none()
            && !opens_fence(trimmed)
            && lines.peek().is_some_and(|next| crate::pipe::starts_table(trimmed, next))
        {
            if !paragraph.is_empty() {
                reader.top(kinds::PARAGRAPH, rich(&join_lines(&paragraph)));
                paragraph.clear();
            }
            let mut rows = vec![line];
            rows.extend(lines.next());
            while let Some(row) = lines.next_if(|row| crate::pipe::has_pipe(row.trim_ascii())) {
                rows.push(row);
            }
            reader.table(&rows);
            continue;
        }
        let continues = !trimmed.is_empty()
            && quoted.is_none()
            && heading(trimmed).is_none()
            && !opens_fence(trimmed)
            && trimmed != EMPTY_PARAGRAPH
            && !is_divider(trimmed)
            && list_item(line).is_none();
        if !continues && !paragraph.is_empty() {
            reader.top(kinds::PARAGRAPH, rich(&join_lines(&paragraph)));
            paragraph.clear();
        }
        if let Some(rest) = quoted {
            quote.push(rest);
        } else if opens_fence(trimmed) {
            let ticks = trimmed.bytes().take_while(|b| *b == b'`').count();
            let (fence, info) = trimmed.split_at(ticks);
            let pad = line.len() - line.trim_ascii_start().len();
            let mut body: Vec<&str> = Vec::new();
            for inner in lines.by_ref() {
                if inner.trim_ascii() == fence {
                    break;
                }
                body.push(dedent(inner, pad));
            }
            let indent = crate::markdown_table_in::indent_of(line);
            reader.fenced(indent, info.trim(), &body.join("\n"));
        } else if is_divider(trimmed) {
            reader.top(kinds::DIVIDER, InlineText::new());
        } else if let Some((indent, kind, checked, item)) = list_item(line) {
            while reader.lists.last().is_some_and(|(open, _)| *open >= indent) {
                reader.lists.pop();
            }
            // An item nested past the depth limit goes in at the deepest
            // level allowed, after the items already there, as a nested
            // paste does, so nothing is dropped.
            reader.lists.truncate(reader.doc.limits().depth.saturating_sub(1));
            let parent = reader.lists.last().map(|(_, id)| *id);
            let mut draft = BlockDraft::new(reader.fresh(), kind).text(rich(item));
            if let Some(checked) = checked {
                draft = draft.prop("checked", PropValue::Bool(checked));
            }
            if let Some(id) = reader.add(parent, draft) {
                reader.lists.push((indent, id));
            }
        } else if let Some((level, title)) = heading(trimmed) {
            // A heading with no text is written as its marker alone.
            let draft = BlockDraft::new(reader.fresh(), kinds::HEADING)
                .text(rich(title))
                .prop("level", PropValue::Int(level.min(3) as i64));
            reader.lists.clear();
            reader.add(None, draft);
        } else if trimmed == EMPTY_PARAGRAPH {
            reader.top(kinds::PARAGRAPH, InlineText::new());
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
