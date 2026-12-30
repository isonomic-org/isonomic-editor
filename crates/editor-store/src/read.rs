// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Building a model snapshot from the replicated document.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

use editor_model::{
    BlockDraft, BlockId, BlockKind, Changes, Content, ContentKind, Document, InlineText, Limits,
    ModelError, Op, Props, Registry, props_size,
};
use loro::cursor::PosType;
use loro::{
    Container, ContainerTrait as _, LoroMap, LoroResult, LoroText, LoroTree, LoroValue, TreeID,
    TreeParentId, ValueOrContainer,
};

use crate::convert;
use crate::tables::census::{TableCensus, take};

/// Key prefixes in a block's replicated map. Properties and tunes
/// are plain values under prefixed keys, so a block owns exactly one
/// nested object: its text.
pub const PROP: &str = "p:";
pub const TUNE: &str = "t:";

/// The replicated objects behind one block.
#[derive(Clone)]
pub struct Handles {
    pub node: TreeID,
    pub meta: LoroMap,
    pub text: LoroText,
}

pub fn text_of(text: &LoroText) -> InlineText {
    convert::inline_from_value(&text.get_richtext_value())
}

/// The rich text in a byte range of the replicated text, read without
/// reading the rest of it.
pub fn slice_of(text: &LoroText, range: Range<usize>) -> LoroResult<InlineText> {
    if range.start >= range.end {
        return Ok(InlineText::new());
    }
    Ok(convert::inline_from(&text.slice_delta(range.start, range.end, PosType::Bytes)?))
}

/// After an edit in `span`, the block's whole text as the replicated
/// text holds it, when that differs from the model's `content`; the
/// library may lend or drop marks differently from the model. Only the
/// span can differ, so only the span is read, and the text is copied
/// only when it does differ.
pub fn patched(
    content: &Content,
    text: &LoroText,
    span: Range<usize>,
) -> LoroResult<Option<InlineText>> {
    let stored = slice_of(text, span.clone())?;
    let model = match content {
        Content::Inline(inline) => inline.slice(span.clone()),
        Content::Plain(plain) => InlineText::plain(plain.get(span.clone()).unwrap_or_default()),
        // A table has no text of its own.
        Content::None | Content::Table(_) => InlineText::new(),
        _ => InlineText::new(),
    };
    if model == stored {
        return Ok(None);
    }
    let mut whole = content.to_inline();
    if whole.replace(span, &stored).is_err() {
        whole = text_of(text);
    }
    Ok(Some(whole))
}

fn child_text(meta: &LoroMap) -> Option<LoroText> {
    match meta.get("text")? {
        ValueOrContainer::Container(Container::Text(text)) => Some(text),
        _ => None,
    }
}

/// Whether a tree node is past the ceiling on what a block may hold,
/// measured as [`materialize`] and the snapshot measure it: text in the
/// replica past it is not decoded; text under it is decoded to count
/// its runs only when the block's type takes marks.
pub fn past_ceiling(meta: &LoroMap, registry: &Registry, limits: &Limits) -> bool {
    let Some(text) = child_text(meta) else { return false };
    if text.len_utf8() > limits.held_text_bytes() {
        return true;
    }
    let Some((_, kind, props, tunes)) = fields(meta) else { return false };
    let kind = kind.map_or_else(|| registry.default_kind(), |kind| BlockKind::new(&kind));
    table_past_ceiling(meta, registry.content(&kind), limits)
        || props.len().max(tunes.len()) > limits.held_props()
        || props_size(&props).saturating_add(props_size(&tunes)) > limits.held_text_bytes()
        || (registry.content(&kind) == ContentKind::Inline
            && text_of(&text).runs().len() > limits.held_runs())
}

/// Whether a table's replica holds more cell objects than a table that
/// is read may (B35).
pub fn table_past_ceiling(meta: &LoroMap, content: ContentKind, limits: &Limits) -> bool {
    content == ContentKind::Table && crate::tables::read::objects(meta) > limits.held_cell_objects()
}

type Fields = (BlockId, Option<String>, Props, Props);

/// A block's ID, type, properties and tunes, from its map's values.
fn fields(meta: &LoroMap) -> Option<Fields> {
    let LoroValue::Map(map) = meta.get_value() else { return None };
    let mut id = None;
    let mut kind = None;
    let (mut props, mut tunes) = (Props::new(), Props::new());
    for (key, value) in map.iter() {
        if let Some(name) = key.strip_prefix(PROP) {
            props.insert(name.to_owned(), convert::from_value(value));
        } else if let Some(name) = key.strip_prefix(TUNE) {
            tunes.insert(name.to_owned(), convert::from_value(value));
        } else if let LoroValue::String(text) = value {
            match key.as_str() {
                "id" => id = text.parse::<BlockId>().ok(),
                "kind" => kind = Some(text.to_string()),
                _ => {}
            }
        }
    }
    Some((id?, kind, props, tunes))
}

/// The IDs of every block the tree has held, deleted ones included,
/// so that an ID source can skip them all. `known` gives the ID of
/// nodes read already, whose maps are not read again; the others are
/// read in the order the replica stores them, which decodes each of its
/// pieces once.
pub fn every_id(tree: &LoroTree, known: &HashMap<TreeID, BlockId>) -> Vec<BlockId> {
    let mut ids: Vec<BlockId> = known.values().copied().collect();
    let metas: Vec<Option<LoroMap>> = tree
        .nodes()
        .into_iter()
        .filter(|node| !known.contains_key(node))
        .map(|node| tree.get_meta(node).ok())
        .collect();
    for place in in_store_order(&metas, |meta| meta.id().to_bytes()) {
        let Some(meta) = &metas[place] else { continue };
        if let Some(LoroValue::String(text)) = meta.get("id").and_then(|id| id.into_value().ok())
            && let Ok(id) = text.parse::<BlockId>()
        {
            ids.push(id);
        }
    }
    ids
}

/// One block's current type, properties, tunes and text. `None` when
/// its map no longer names `id`, or no longer holds the text object the
/// block was read with: only a full read can say what it is then.
pub fn block_of(
    id: BlockId,
    handles: &Handles,
    registry: &Registry,
) -> Option<(BlockKind, Props, Props, InlineText)> {
    let (held, kind, props, tunes, text) = node_of(&handles.meta, registry)?;
    if held != id || text.id() != handles.text.id() {
        return None;
    }
    Some((kind, props, tunes, text_of(&text)))
}

/// A block as its tree node holds it now: its ID, type, properties and
/// tunes, and its text object.
pub fn node_of(
    meta: &LoroMap,
    registry: &Registry,
) -> Option<(BlockId, BlockKind, Props, Props, LoroText)> {
    let (id, kind, props, tunes) = fields(meta)?;
    let kind = kind.map_or_else(|| registry.default_kind(), |kind| BlockKind::new(&kind));
    Some((id, kind, props, tunes, child_text(meta)?))
}

/// What a read of the whole tree made.
pub struct Materialized {
    pub doc: Document,
    pub handles: HashMap<BlockId, Handles>,
    /// Every node of the tree became a block.
    pub exact: bool,
    /// Nodes left out for a reason their own content cannot change:
    /// under a node that was left out, or past the limit on blocks or
    /// depth. An edit to one of them changes nothing a read would make
    /// while the tree keeps its shape.
    pub shut: HashSet<TreeID>,
    /// What the store keeps of each table beside the snapshot. Tables
    /// hold their rows, columns and settings, and no cell yet.
    pub tables: HashMap<BlockId, TableCensus>,
    /// Tables in document order, collected while adopting the blocks.
    pub table_order: Vec<BlockId>,
}

/// Reads the whole tree. Nodes that are malformed, duplicated, past
/// the limit on blocks or depth, or past the ceiling on what a block
/// may hold ([`Limits::ceiling`]) are skipped with everything under
/// them; nothing panics. A block's content is otherwise taken as the
/// replica holds it, past a content limit or not, so the snapshot
/// never differs from the replica in a block it has. The flag returned tells
/// whether every node became a block.
///
/// The library keeps each block's two objects compressed, in the order
/// of their identifiers, and decodes one the first time it is read. A
/// long document read in document order jumps about in that store and
/// decodes the same stretches again and again, so the maps are read in
/// the store's order, then the texts, and the snapshot is put together
/// in document order afterwards.
pub fn materialize(tree: &LoroTree, registry: &Arc<Registry>, limits: &Limits) -> Materialized {
    // Document order: each node with the place of its parent in the list.
    let mut nodes: Vec<(Option<usize>, TreeID)> = Vec::new();
    let roots = tree.children(TreeParentId::Root).unwrap_or_default();
    let mut stack: Vec<(Option<usize>, TreeID)> =
        roots.into_iter().rev().map(|node| (None, node)).collect();
    while let Some((parent, node)) = stack.pop() {
        let place = nodes.len();
        nodes.push((parent, node));
        let children = tree.children(TreeParentId::Node(node)).unwrap_or_default();
        stack.extend(children.into_iter().rev().map(|child| (Some(place), child)));
    }

    let metas: Vec<Option<LoroMap>> =
        nodes.iter().map(|(_, node)| tree.get_meta(*node).ok()).collect();
    let mut read: Vec<Option<(Fields, LoroText)>> = Vec::new();
    read.resize_with(nodes.len(), || None);
    for place in in_store_order(&metas, |meta| meta.id().to_bytes()) {
        let Some(meta) = &metas[place] else { continue };
        read[place] = fields(meta).zip(child_text(meta));
    }
    let mut texts: Vec<Option<InlineText>> = Vec::new();
    texts.resize_with(nodes.len(), || None);
    for place in in_store_order(&read, |(_, text)| text.id().to_bytes()) {
        // Text past the ceiling is not decoded: the block is left out.
        texts[place] = read[place]
            .as_ref()
            .filter(|(_, text)| text.len_utf8() <= limits.held_text_bytes())
            .map(|(_, text)| text_of(text));
    }

    let mut doc = Document::with_limits(registry.clone(), limits.clone());
    let mut handles = HashMap::with_capacity(nodes.len());
    // The block each place became, for its children to hang off; a
    // block that was refused takes everything under it with it.
    let mut placed: Vec<Option<BlockId>> = vec![None; nodes.len()];
    let mut shut = HashSet::new();
    let mut tables = HashMap::new();
    let mut table_order = Vec::new();
    for (place, (parent, node)) in nodes.iter().enumerate() {
        let parent = match parent {
            Some(parent) => match placed[*parent] {
                Some(id) => Some(id),
                None => {
                    shut.insert(*node);
                    continue;
                }
            },
            None => None,
        };
        let (Some(((id, kind, props, tunes), text)), Some(inline), Some(meta)) =
            (read[place].take(), texts[place].take(), metas[place].clone())
        else {
            continue;
        };
        let kind = kind.unwrap_or_else(|| registry.default_kind().to_string());
        if table_past_ceiling(&meta, registry.content(&BlockKind::new(&kind)), limits) {
            continue;
        }
        let draft = BlockDraft::new(id, &kind).props(props).tunes(tunes).text(inline);
        let index = doc.children(parent).len();
        match doc.adopt(&Op::InsertBlock { parent, index, block: draft }) {
            Ok(()) => {}
            Err(ModelError::Limit("blocks" | "depth")) => {
                shut.insert(*node);
                continue;
            }
            Err(_) => continue,
        }
        placed[place] = Some(id);
        if doc.get(id).is_some_and(|block| block.content.table().is_some()) {
            // The cells are read afterwards, all or some (B36).
            table_order.push(id);
            let census = tables.entry(id).or_default();
            let read = crate::tables::read::lists(&meta, limits);
            let _ = take(&mut doc, census, (id, &meta), read, limits);
        }
        handles.insert(id, Handles { node: *node, meta, text });
    }
    let exact = handles.len() == nodes.len();
    Materialized { doc, handles, exact, shut, tables, table_order }
}

/// The places of the items that are there, in the order the library
/// stores what `key` names.
fn in_store_order<T>(items: &[Option<T>], key: impl Fn(&T) -> Vec<u8>) -> Vec<usize> {
    let mut order: Vec<(Vec<u8>, usize)> = items
        .iter()
        .enumerate()
        .filter_map(|(place, item)| item.as_ref().map(|item| (key(item), place)))
        .collect();
    order.sort_unstable();
    order.into_iter().map(|(_, place)| place).collect()
}

/// What differs between two snapshots.
pub fn diff(old: &Document, new: &Document) -> Changes {
    let mut changes = Changes::default();
    for id in new.flat() {
        match (old.get(id), new.get(id)) {
            (None, _) => changes.added.push(id),
            (Some(before), Some(after)) => {
                if old.parent(id) != new.parent(id) {
                    changes.moved.push(id);
                }
                if before != after {
                    changes.changed.push(id);
                }
                if let (Some(old), Some(new)) = (before.content.table(), after.content.table())
                    && (old.rows() != new.rows() || old.columns() != new.columns())
                {
                    changes.rows.push(id);
                }
            }
            _ => {}
        }
    }
    changes.removed = old.flat().into_iter().filter(|id| !new.contains(*id)).collect();
    changes
}
