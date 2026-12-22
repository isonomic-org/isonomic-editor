// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use editor_formats::{block_to_json, to_markdown};
use editor_model::{Block, BlockDraft, BlockId, CellKey, Document, Op, Table};
use serde_json::{Map, Value, json};

use crate::{Code, Format, Read, Refusal};

/// Blocks in one page of a read.
pub const MOST_PAGE_BLOCKS: usize = 1_000;
const PAGE_BLOCKS: usize = 200;
/// Bytes of JSON in one page of a read. A block that is over this by
/// itself is given with the start of its text only.
pub const MOST_PAGE_BYTES: usize = 256 << 10;

pub(crate) fn read(doc: &Document, read: &Read) -> Result<Value, Refusal> {
    let unknown = |id: BlockId| Refusal::new(Code::UnknownBlock, format!("unknown block {id}"));
    let blocks = match read.under {
        Some(id) if !doc.contains(id) => return Err(unknown(id)),
        Some(id) => doc.subtree(id),
        None => doc.flat(),
    };
    let place = |id: BlockId| blocks.iter().position(|b| *b == id).ok_or_else(|| unknown(id));
    let start = read.from.map_or(Ok(0), place)?;
    let end = read.to.map_or(Ok(blocks.len()), |id| place(id).map(|at| at + 1))?;
    let limit = read.limit.unwrap_or(PAGE_BLOCKS).clamp(1, MOST_PAGE_BLOCKS);

    let (mut page, mut bytes, mut next) = (Vec::new(), 0, None);
    for id in blocks.get(start..end).unwrap_or_default() {
        let Some(block) = doc.get(*id) else { continue };
        let mut entry = entry(doc, block, read.format);
        let mut size = entry.to_string().len();
        if size > MOST_PAGE_BYTES {
            entry = cut(doc, block);
            size = entry.to_string().len();
        }
        if page.len() == limit || (bytes + size > MOST_PAGE_BYTES && !page.is_empty()) {
            next = Some(id.to_string());
            break;
        }
        bytes += size;
        page.push(entry);
    }
    let mut out = json!({ "blocks": page });
    if let Some(next) = next {
        out["next"] = next.into();
    }
    Ok(out)
}

/// What every entry says of its block.
fn place_of(doc: &Document, block: &Block) -> Map<String, Value> {
    let mut out = Map::new();
    out.insert("id".into(), block.id.to_string().into());
    out.insert(
        "depth".into(),
        (doc.path(block.id).map_or(0, |path| path.len().saturating_sub(1))).into(),
    );
    if let Some(parent) = doc.parent(block.id) {
        out.insert("parent".into(), parent.to_string().into());
    }
    out
}

fn entry(doc: &Document, block: &Block, format: Format) -> Value {
    let mut out = place_of(doc, block);
    if format == Format::Markdown
        && let Some(alone) = alone(doc, block)
    {
        out.insert("markdown".into(), to_markdown(&alone).trim_end().into());
        return Value::Object(out);
    }
    // In JSON too when a block does not stand by itself.
    let mut childless = block.clone();
    childless.children.clear();
    if let Value::Object(mut parts) = block_to_json(doc, &childless) {
        parts.remove("children");
        out.extend(parts);
    }
    Value::Object(out)
}

/// The block without its children as a document of its own.
fn alone(doc: &Document, block: &Block) -> Option<Document> {
    let mut out = Document::with_limits(doc.registry().clone(), doc.limits().clone());
    let mut draft = BlockDraft::of_kind(block.id, block.kind.clone())
        .props(block.props.clone())
        .tunes(block.tunes.clone())
        .text(block.content.to_inline());
    draft.table = block.content.table().map(Table::to_draft);
    out.apply(&Op::InsertBlock { parent: None, index: 0, block: draft }).ok()?;
    Some(out)
}

/// An entry for a block too large for a page: its type, the start of
/// its text and how long that is. The text of a table is its cells',
/// with a tab between two and each row on a line.
fn cut(doc: &Document, block: &Block) -> Value {
    let mut out = place_of(doc, block);
    let table = block.content.table();
    let cells = table.map(cells);
    let text = cells.as_deref().unwrap_or(block.content.text());
    // Escaped, a byte of text may take six of JSON.
    let mut end = text.len().min(MOST_PAGE_BYTES / 8);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    out.insert("type".into(), block.kind.as_str().chars().take(256).collect::<String>().into());
    out.insert("text".into(), text[..end].into());
    let mut cut = json!({ "text_bytes": text.len() });
    if let Some(table) = table {
        cut["rows"] = table.rows().len().into();
        cut["columns"] = table.columns().len().into();
    }
    out.insert("cut".into(), cut);
    Value::Object(out)
}

fn cells(table: &Table) -> String {
    let mut out = String::new();
    for row in table.rows() {
        for (at, column) in table.columns().iter().enumerate() {
            if at > 0 {
                out.push('\t');
            }
            if let Some(cell) = table.cell(CellKey::new(*row, column.id)) {
                out.push_str(cell.text());
            }
        }
        out.push('\n');
    }
    out
}
