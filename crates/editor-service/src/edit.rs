// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;
use std::ops::Range;

use editor_formats::from_markdown_with_limits;
use editor_model::{
    BlockDraft, BlockId, BlockKind, ContentKind, Document, IdSource, InlineText, Intent,
    ModelError, Op, Table, Transaction, kinds,
};
use editor_store::AgentSession;
use serde_json::{Value, json};

use crate::{Code, Edge, MOST_OPERATIONS, NewBlock, Operation, Place, Refusal};

/// Applies the operations as one transaction.
pub(crate) fn edit(session: &mut AgentSession, operations: &[Operation]) -> Result<Value, Refusal> {
    if operations.is_empty() || operations.len() > MOST_OPERATIONS {
        let why = format!("an edit has 1 to {MOST_OPERATIONS} operations");
        return Err(Refusal::new(Code::BadRequest, why));
    }
    let mut draft = Draft::new(session.read());
    for (at, operation) in operations.iter().enumerate() {
        draft
            .add(operation, session.store_mut().ids())
            .map_err(|why| Refusal::new(why.code, format!("operation {at}: {}", why.message)))?;
    }
    let mut tx = Transaction::new(Intent::Agent);
    tx.ops = draft.ops;
    let changes = session.apply(&tx)?;
    let inserted: Vec<String> = draft.inserted.iter().map(BlockId::to_string).collect();
    Ok(json!({
        "inserted": inserted,
        "added": changes.added.len(),
        "removed": changes.removed.len(),
        "moved": changes.moved.len(),
        "changed": changes.changed.len(),
    }))
}

/// An edit being made: each operation is tried on a copy of the
/// document, so that the next one sees what it did.
pub(crate) struct Draft {
    doc: Document,
    ops: Vec<Op>,
    /// The outermost blocks put in.
    inserted: Vec<BlockId>,
}

impl Draft {
    fn new(doc: Document) -> Self {
        Self { doc, ops: Vec::new(), inserted: Vec::new() }
    }

    fn push(&mut self, op: Op) -> Result<(), Refusal> {
        self.doc.apply(&op)?;
        self.ops.push(op);
        Ok(())
    }

    fn add(&mut self, operation: &Operation, ids: &mut dyn IdSource) -> Result<(), Refusal> {
        match operation {
            Operation::Insert { after, into, at, markdown, block } => {
                let place = Place::of(*after, *into, *at)?;
                let (parent, index) = spot(&self.doc, place, None)?;
                match (markdown, block) {
                    (Some(markdown), None) => self.insert_markdown(parent, index, markdown, ids),
                    (None, Some(block)) => {
                        let draft = new_block(&self.doc, block, ids)?;
                        self.insert(parent, index, draft)
                    }
                    _ => Err(bad("give one of `markdown` and `block`")),
                }
            }
            Operation::ReplaceText { id, find, range, text, markdown } => {
                let block = self.doc.get(*id).ok_or(ModelError::UnknownBlock(*id))?;
                if !self.doc.registry().edits_text(block) {
                    return Err(ModelError::NoText.into());
                }
                let range = stretch(block.content.text(), find.as_deref(), *range)?;
                let with = match (text, markdown) {
                    (Some(text), None) => InlineText::plain(text),
                    (None, Some(markdown)) => inline(&self.doc, markdown, ids)?,
                    _ => return Err(bad("give one of `text` and `markdown`")),
                };
                self.push(Op::ReplaceText { id: *id, range, with })
            }
            Operation::SetProps { id, props } => {
                for (key, value) in props {
                    self.push(Op::SetProp { id: *id, key: key.clone(), value: value.clone() })?;
                }
                // Also when it sets nothing.
                self.known(*id)
            }
            Operation::SetType { id, kind } => {
                let kind = known_kind(&self.doc, kind)?;
                self.takes_type(*id, &kind)?;
                self.push(Op::SetKind { id: *id, kind })
            }
            Operation::Move { id, after, into, at } => {
                self.known(*id)?;
                let (parent, index) = spot(&self.doc, Place::of(*after, *into, *at)?, Some(*id))?;
                if let Some(block) = self.doc.get(*id) {
                    fits(&self.doc, parent, &block.kind)?;
                }
                self.push(Op::MoveBlock { id: *id, parent, index })
            }
            Operation::Delete { id } => self.push(Op::RemoveBlock { id: *id }),
        }
    }

    fn known(&self, id: BlockId) -> Result<(), Refusal> {
        match self.doc.contains(id) {
            true => Ok(()),
            false => Err(ModelError::UnknownBlock(id).into()),
        }
    }

    /// Refuses a type that does not go where the block is, does not
    /// take the blocks in it, or would drop its text.
    fn takes_type(&self, id: BlockId, kind: &BlockKind) -> Result<(), Refusal> {
        let block = self.doc.get(id).ok_or(ModelError::UnknownBlock(id))?;
        fits(&self.doc, self.doc.parent(id), kind)?;
        for child in self.doc.children(Some(id)).iter().filter_map(|id| self.doc.get(*id)) {
            goes_in(&self.doc, Some(kind), &child.kind)?;
        }
        if !block.content.text().is_empty() && !holds_text(&self.doc, kind) {
            return Err(no_text(kind));
        }
        Ok(())
    }

    /// Puts in one of the outermost blocks.
    fn insert(
        &mut self,
        parent: Option<BlockId>,
        index: usize,
        block: BlockDraft,
    ) -> Result<(), Refusal> {
        fits(&self.doc, parent, &block.kind)?;
        self.inserted.push(block.id);
        self.push(Op::InsertBlock { parent, index, block })
    }

    /// Puts in the blocks the Markdown makes, each with a new ID: a
    /// block carried in a tagged fence names its own, which may be in
    /// the document already.
    fn insert_markdown(
        &mut self,
        parent: Option<BlockId>,
        index: usize,
        markdown: &str,
        ids: &mut dyn IdSource,
    ) -> Result<(), Refusal> {
        let read = parse(&self.doc, markdown, ids)?;
        if read.is_empty() {
            return Err(bad("the Markdown holds no block"));
        }
        let mut fresh: HashMap<BlockId, BlockId> = HashMap::new();
        let mut top = 0;
        for old in read.flat() {
            let Some(block) = read.get(old) else { continue };
            let id = ids.next_id();
            fresh.insert(old, id);
            let props = self.doc.registry().duplicated(&block.kind, &block.props);
            let mut draft = BlockDraft::of_kind(id, block.kind.clone())
                .props(props)
                .tunes(block.tunes.clone())
                .text(block.content.to_inline());
            draft.table = block.content.table().map(Table::to_draft);
            match read.parent(old).and_then(|parent| fresh.get(&parent).copied()) {
                Some(under) => {
                    let index = self.doc.children(Some(under)).len();
                    self.push(Op::InsertBlock { parent: Some(under), index, block: draft })?;
                }
                None => {
                    self.insert(parent, index + top, draft)?;
                    top += 1;
                }
            }
        }
        Ok(())
    }
}

fn bad(why: &str) -> Refusal {
    Refusal::new(Code::BadRequest, why)
}

/// Whether blocks of this type have text of their own.
fn holds_text(doc: &Document, kind: &BlockKind) -> bool {
    let content = doc.registry().get(kind).map(|schema| &schema.content);
    matches!(content, Some(ContentKind::Inline | ContentKind::Plain))
}

fn no_text(kind: &BlockKind) -> Refusal {
    Refusal::new(Code::Refused, format!("a {} has no text of its own", kind.as_str()))
}

/// A draft of one block of a type the document knows, with properties
/// that fit it: the model checks those of an edit, not of an insert.
pub(crate) fn new_block(
    doc: &Document,
    block: &NewBlock,
    ids: &mut dyn IdSource,
) -> Result<BlockDraft, Refusal> {
    let kind = known_kind(doc, &block.kind)?;
    if !block.text.is_empty() && !holds_text(doc, &kind) {
        return Err(no_text(&kind));
    }
    let id = ids.next_id();
    if !block.props.is_empty() {
        let mut trial = Document::with_limits(doc.registry().clone(), doc.limits().clone());
        let bare = BlockDraft::of_kind(id, kind.clone());
        trial.apply(&Op::InsertBlock { parent: None, index: 0, block: bare })?;
        for (key, value) in &block.props {
            trial.apply(&Op::SetProp { id, key: key.clone(), value: Some(value.clone()) })?;
        }
    }
    Ok(BlockDraft::of_kind(id, kind)
        .props(block.props.clone())
        .text(InlineText::plain(&block.text)))
}

fn known_kind(doc: &Document, kind: &str) -> Result<BlockKind, Refusal> {
    let kind = BlockKind::new(kind);
    if !doc.registry().is_known(&kind) {
        let why = format!("there is no block type {:?}", kind.as_str());
        return Err(Refusal::new(Code::Refused, why));
    }
    Ok(kind)
}

/// Refuses a child its parent's type does not take, which would be
/// moved elsewhere.
pub(crate) fn fits(
    doc: &Document,
    parent: Option<BlockId>,
    kind: &BlockKind,
) -> Result<(), Refusal> {
    goes_in(doc, parent.and_then(|id| doc.get(id)).map(|parent| &parent.kind), kind)
}

fn goes_in(doc: &Document, parent: Option<&BlockKind>, kind: &BlockKind) -> Result<(), Refusal> {
    let refused = |why| Err(Refusal::new(Code::Refused, why));
    let kind_name = kind.as_str();
    if kind_name == kinds::COLUMN && parent.is_none_or(|p| p.as_str() != kinds::COLUMN_LIST) {
        return refused(format!("a {kind_name} only goes inside a {}", kinds::COLUMN_LIST));
    }
    match parent {
        Some(parent) if !doc.registry().allows_child(parent, kind) => {
            refused(format!("a {kind_name} does not go inside a {}", parent.as_str()))
        }
        _ => Ok(()),
    }
}

/// The parent and index a place stands for; when `moving` a block,
/// counted without it.
pub(crate) fn spot(
    doc: &Document,
    place: Place,
    moving: Option<BlockId>,
) -> Result<(Option<BlockId>, usize), Refusal> {
    let (parent, index) = match place {
        Place::After(id) => {
            let at = doc.index_in_parent(id).ok_or(ModelError::UnknownBlock(id))?;
            (doc.parent(id), at + 1)
        }
        Place::Into(id) if !doc.contains(id) => return Err(ModelError::UnknownBlock(id).into()),
        Place::Into(id) => (Some(id), doc.children(Some(id)).len()),
        Place::At(Edge::Start) => (None, 0),
        Place::At(Edge::End) => (None, doc.root().len()),
    };
    let before = moving.filter(|id| doc.parent(*id) == parent);
    let before = before.and_then(|id| doc.index_in_parent(id)).is_some_and(|at| at < index);
    Ok((parent, index - usize::from(before)))
}

/// The bytes of `text` an operation names.
fn stretch(
    text: &str,
    find: Option<&str>,
    range: Option<(usize, usize)>,
) -> Result<Range<usize>, Refusal> {
    match (find, range) {
        (None, None) => Ok(0..text.len()),
        (None, Some((from, to))) if from <= to => Ok(from..to),
        (None, Some(_)) => Err(bad("the range ends before it starts")),
        (Some(_), Some(_)) => Err(bad("give one of `find` and `range`")),
        (Some(""), None) => Err(bad("`find` is empty")),
        (Some(find), None) => {
            let refused = |why| Err(Refusal::new(Code::Refused, why));
            match (text.find(find), text.rfind(find)) {
                (Some(first), Some(last)) if first == last => Ok(first..first + find.len()),
                (None, _) => refused("the text to find is not in the block"),
                _ => refused("the text to find is in the block more than once"),
            }
        }
    }
}

fn parse(doc: &Document, markdown: &str, ids: &mut dyn IdSource) -> Result<Document, Refusal> {
    let read =
        from_markdown_with_limits(markdown, doc.registry().clone(), ids, doc.limits().clone())
            .map_err(|error| Refusal::new(Code::Refused, error.to_string()))?;
    if !read.cut.is_empty() {
        return Err(ModelError::Limit("text per block").into());
    }
    Ok(read.doc)
}

/// One paragraph of Markdown as rich text.
fn inline(doc: &Document, markdown: &str, ids: &mut dyn IdSource) -> Result<InlineText, Refusal> {
    let read = parse(doc, markdown, ids)?;
    match read.flat().as_slice() {
        [] => Ok(InlineText::new()),
        [only] => match read.get(*only) {
            Some(block) if block.kind == doc.registry().default_kind() => {
                Ok(block.content.to_inline())
            }
            _ => Err(bad("the Markdown is not a paragraph; use `text` for text as written")),
        },
        _ => Err(bad("the Markdown is more than one paragraph; insert it instead")),
    }
}
