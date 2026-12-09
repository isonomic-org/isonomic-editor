// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use editor_model::{
    Block, BlockDraft, BlockId, BlockKind, Content, ContentKind, Document, InlineText, Limits,
    Mark, MarkKind, Op, PropValue, Props, Registry, TABLE_KEY,
};
use serde_json::{Map, Value, json};

use crate::FormatError;
use crate::json_inline::inline_from;
use crate::json_table::{AROUND_CELL_VALUES, MOST_CELL_VALUE_LEVELS, table_from, table_json};

/// The format tag every canonical document carries.
pub const FORMAT: &str = "isonomic.doc/1";

fn props_json(props: &Props) -> Value {
    serde_json::to_value(props).unwrap_or_else(|_| json!({}))
}

fn inline_json(inline: &InlineText) -> Value {
    inline_json_within(inline, usize::MAX)
}

/// As [`inline_json`], with every atom attribute nested deeper than
/// `depth` left out.
fn inline_json_within(inline: &InlineText, depth: usize) -> Value {
    let mut marks: Vec<Value> = Vec::new();
    for kind in MarkKind::ALL {
        let mut open: Option<(usize, usize, Mark)> = None;
        for (span, run) in inline.spans() {
            let here = run.marks.get(kind);
            match (&mut open, here) {
                (Some((_, end, mark)), Some(next)) if *mark == next && *end == span.start => {
                    *end = span.end;
                }
                (slot, here) => {
                    if let Some(done) = slot.take() {
                        marks.push(mark_json(done));
                    }
                    *slot = here.map(|mark| (span.start, span.end, mark));
                }
            }
        }
        if let Some(done) = open {
            marks.push(mark_json(done));
        }
    }
    let atoms: Vec<Value> = inline
        .spans()
        .filter_map(|(span, run)| {
            let atom = run.atom.as_ref()?;
            let mut attrs = atom.attrs.clone();
            attrs.retain(|_, value| value.depth() <= depth);
            Some(json!({ "at": span.start, "kind": atom.kind, "attrs": props_json(&attrs) }))
        })
        .collect();
    let mut out = Map::new();
    out.insert("text".into(), Value::from(inline.text()));
    if !marks.is_empty() {
        out.insert("marks".into(), Value::Array(marks));
    }
    if !atoms.is_empty() {
        out.insert("atoms".into(), Value::Array(atoms));
    }
    Value::Object(out)
}

fn mark_json((start, end, mark): (usize, usize, Mark)) -> Value {
    let mut out = json!({ "start": start, "end": end, "type": mark.kind().key() });
    if let Some(value) = mark.value() {
        out["value"] = Value::from(value);
    }
    out
}

fn block_value(doc: &Document, block: &Block) -> Value {
    let content = match &block.content {
        // A block of a type the registry does not know that holds
        // `$table` as stored, and no text, is a table a reader that
        // knows none kept: written as it came.
        Content::Inline(inline)
            if inline.is_empty()
                && block.props.contains_key(TABLE_KEY)
                && !doc.registry().is_known(&block.kind) =>
        {
            Value::Null
        }
        Content::Inline(inline) => inline_json(inline),
        Content::Plain(text) => json!({ "text": text }),
        // A table has no text of its own: its `content` is null.
        Content::None | Content::Table(_) => Value::Null,
        _ => Value::Null,
    };
    let mut props = props_json(&block.props);
    if let (Content::Table(table), Value::Object(props)) = (&block.content, &mut props) {
        let cell = |text: &InlineText| inline_json_within(text, MOST_CELL_VALUE_LEVELS);
        props.insert(TABLE_KEY.into(), table_json(table, cell));
    }
    let children: Vec<Value> = block
        .children
        .iter()
        .filter_map(|id| doc.get(*id))
        .map(|child| block_value(doc, child))
        .collect();
    json!({
        "id": block.id.to_string(),
        "type": block.kind.as_str(),
        "props": props,
        "tunes": props_json(&block.tunes),
        "content": content,
        "children": children,
    })
}

/// Rebuilds every object with its keys in sorted order. Canonical
/// output must not depend on how the JSON library happens to be
/// configured by some other crate in the build.
fn sorted(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<(String, Value)> = map.into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            Value::Object(entries.into_iter().map(|(key, value)| (key, sorted(value))).collect())
        }
        Value::Array(items) => Value::Array(items.into_iter().map(sorted).collect()),
        other => other,
    }
}

/// One block and everything under it, in canonical form.
pub fn block_to_json(doc: &Document, block: &Block) -> Value {
    sorted(block_value(doc, block))
}

/// The canonical form: object keys sorted, arrays in document order.
pub fn to_json(doc: &Document) -> Value {
    to_json_head(doc, usize::MAX)
}

/// The canonical form of the first `blocks` top-level blocks and
/// everything under them: a document of its own, read by [`from_json`].
pub fn to_json_head(doc: &Document, blocks: usize) -> Value {
    let blocks: Vec<Value> = doc
        .root()
        .iter()
        .take(blocks)
        .filter_map(|id| doc.get(*id))
        .map(|block| block_value(doc, block))
        .collect();
    sorted(json!({ "format": FORMAT, "blocks": blocks }))
}

pub fn to_json_string(doc: &Document) -> String {
    serde_json::to_string_pretty(&to_json(doc)).unwrap_or_default()
}

pub(crate) fn props_from(value: Option<&Value>) -> Props {
    value.and_then(|value| serde_json::from_value(value.clone()).ok()).unwrap_or_default()
}

/// Reads one block object into a draft, without its children, as a
/// block to add to `doc`. A `table` lifts `$table` out of its
/// properties into its rows, columns and cells, ignores its `content`,
/// and is an empty table when it has no `$table`; on a block of any
/// other type `$table` is a property like any other.
pub(crate) fn block_draft(value: &Value, doc: &Document) -> Result<BlockDraft, FormatError> {
    let kind = value.get("type").and_then(Value::as_str).map(BlockKind::new);
    if kind.is_none_or(|kind| doc.registry().content(&kind) != ContentKind::Table) {
        return draft_from(value);
    }
    let props = value.get("props").and_then(Value::as_object).map(|props| {
        let others = props.iter().filter(|(key, _)| *key != TABLE_KEY);
        Value::Object(others.map(|(key, value)| (key.clone(), value.clone())).collect())
    });
    let mut draft = draft_of(value, props.as_ref(), None)?;
    let raw = value.get("props").and_then(|props| props.get(TABLE_KEY));
    let room = doc.limits().document_cells.saturating_sub(doc.filled_cells());
    draft = draft.table(table_from(raw, doc.limits(), room));
    Ok(draft)
}

/// Reads one block object into a draft, without its children.
pub(crate) fn draft_from(value: &Value) -> Result<BlockDraft, FormatError> {
    draft_of(value, value.get("props"), value.get("content"))
}

/// A draft of the block's ID, type and tunes, with the properties and
/// the content given.
fn draft_of(
    value: &Value,
    props: Option<&Value>,
    content: Option<&Value>,
) -> Result<BlockDraft, FormatError> {
    let field = |key: &str| value.get(key).and_then(Value::as_str);
    let id: BlockId = field("id")
        .and_then(|id| id.parse().ok())
        .ok_or_else(|| FormatError::Syntax("a block has no valid id".into()))?;
    let kind = field("type").ok_or_else(|| FormatError::Syntax("a block has no type".into()))?;
    Ok(BlockDraft::new(id, kind)
        .props(props_from(props))
        .tunes(props_from(value.get("tunes")))
        .text(content.map(inline_from).unwrap_or_default()))
}

/// How many block levels the reader makes room for at most, whatever
/// the depth limit, so that reading never runs out of stack.
const MOST_BLOCK_LEVELS: usize = 128;

/// How deep a property value may nest for the reader to make room for
/// it, whatever the limit on that, for the same reason.
const MOST_VALUE_LEVELS: usize = 128;

/// The levels of JSON inside a block around the deepest property
/// value: the content object, its list of atoms, an atom and its
/// attributes. An atom attribute in a table's cell has
/// [`AROUND_CELL_VALUES`] around it.
const AROUND_VALUES: usize = 4;

/// The deepest nesting of arrays and objects in `text`, strings
/// skipped. Malformed input gives some number; the parser refuses it.
pub(crate) fn nesting(text: &str) -> usize {
    let (mut depth, mut most) = (0usize, 0usize);
    let (mut in_string, mut escaped) = (false, false);
    for byte in text.bytes() {
        match (in_string, byte) {
            (true, _) if escaped => escaped = false,
            (true, b'\\') => escaped = true,
            (true, b'"') | (false, b'"') => in_string = !in_string,
            (false, b'[' | b'{') => {
                depth += 1;
                most = most.max(depth);
            }
            (false, b']' | b'}') => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    most
}

/// Parses `text` as JSON nested no deeper than a document under
/// `limits` can be written: two levels per block level (the block and
/// its list of children) up to the depth limit, the document's own
/// object, and inside a block [`AROUND_VALUES`] around a value nested
/// as deep as the limit on that allows, or a table's around an atom
/// attribute in a cell nested as deep as written. Deeper input is
/// refused before it is parsed.
/// A fence body, one block subtree with no document object, fits the
/// same bound.
pub(crate) fn parse(text: &str, limits: &Limits) -> Result<Value, FormatError> {
    let levels = limits.depth.clamp(1, MOST_BLOCK_LEVELS);
    let values = limits.value_depth.min(MOST_VALUE_LEVELS);
    let inside = (AROUND_VALUES + values).max(AROUND_CELL_VALUES + MOST_CELL_VALUE_LEVELS);
    if nesting(text) > levels * 2 + 1 + inside {
        return Err(FormatError::Syntax("nested too deeply".into()));
    }
    let syntax = |error: serde_json::Error| FormatError::Syntax(error.to_string());
    let mut parser = serde_json::Deserializer::from_str(text);
    parser.disable_recursion_limit();
    let mut values = parser.into_iter::<Value>();
    let root = values.next().ok_or_else(|| FormatError::Syntax("no document".into()))?;
    let root = root.map_err(syntax)?;
    if !text[values.byte_offset()..].trim_start_matches([' ', '\t', '\n', '\r']).is_empty() {
        return Err(FormatError::Syntax("trailing characters".into()));
    }
    Ok(root)
}

/// Reads a canonical document. Malformed input is an error; a block
/// that repeats an ID or passes a limit is skipped with its children,
/// except that a property, tune or atom attribute nested past the limit
/// on that is left out and the block kept ([`Document::import`]).
pub fn from_json(
    text: &str,
    registry: Arc<Registry>,
    limits: Limits,
) -> Result<Document, FormatError> {
    if text.len() > limits.paste_bytes {
        return Err(FormatError::TooLarge);
    }
    let root = parse(text, &limits)?;
    match root.get("format").and_then(Value::as_str) {
        Some(FORMAT) => {}
        other => {
            return Err(FormatError::Unsupported(other.unwrap_or("no format").to_owned()));
        }
    }
    let blocks = root
        .get("blocks")
        .and_then(Value::as_array)
        .ok_or_else(|| FormatError::Syntax("no blocks".into()))?;
    let mut doc = Document::with_limits(registry, limits);
    let mut stack: Vec<(Option<BlockId>, &Value)> =
        blocks.iter().rev().map(|block| (None, block)).collect();
    while let Some((parent, value)) = stack.pop() {
        let block = block_draft(value, &doc)?;
        let id = block.id;
        let index = doc.children(parent).len();
        if doc.import(&Op::InsertBlock { parent, index, block }).is_err() {
            continue;
        }
        let children = value.get("children").and_then(Value::as_array);
        stack.extend(children.into_iter().flatten().rev().map(|child| (Some(id), child)));
    }
    Ok(doc)
}

/// A property as the value a fenced Markdown block carries.
pub(crate) fn prop_text(value: &PropValue) -> String {
    match value {
        PropValue::Text(text) => text.clone(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}
