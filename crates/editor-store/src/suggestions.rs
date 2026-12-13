// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Suggestion mode (B14): edits recorded as suggestions that others
//! accept or reject, one suggestion at a time.
//!
//! A suggestion is kept beside the document, as a replicated record of
//! its own like the comments, and the document does not change until
//! one is accepted. Each edit it holds is placed by anchors or block
//! IDs, so it applies where its text is when it is accepted, whatever
//! was edited in between. Suggested text is plain: marks and inline
//! atoms of a recorded edit are not kept.

use editor_model::{
    BlockDraft, BlockId, BlockKind, Changes, IdSource, InlineText, Intent, ModelError, Op,
    Position, Transaction,
};
use loro::{ExportMode, LoroDoc, LoroList, LoroMap, LoroValue, ValueOrContainer, VersionVector};

use crate::error::replication;
use crate::{Store, StoreError};

const ALL: &str = "suggestions";
/// The most edits one suggestion holds.
pub const MOST_SUGGESTED_EDITS: usize = 1000;

/// A suggestion's ID: the replica that made it and a count of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SuggestionId(pub u128);

/// Where a suggestion stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Pending,
    Accepted,
    Rejected,
}

/// One suggested edit, where it is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Suggested {
    /// Replace the text from `start` to `end` with `with`: an insertion
    /// when they are equal, a deletion when `with` is empty. The range
    /// is `None` when its text is gone.
    Replace {
        range: Option<(Position, Position)>,
        with: String,
    },
    /// A new block of `kind` with `text`, under `parent` after `after`
    /// (first when `None`).
    Insert {
        parent: Option<BlockId>,
        after: Option<BlockId>,
        kind: String,
        text: String,
    },
    Remove {
        block: BlockId,
    },
    SetKind {
        block: BlockId,
        kind: String,
    },
}

/// A suggestion, as it is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub id: SuggestionId,
    pub author: String,
    pub at: u64,
    pub status: Status,
    pub edits: Vec<Suggested>,
}

/// The suggestions on one document.
pub struct Suggestions {
    doc: LoroDoc,
    next: u64,
}

impl Suggestions {
    pub fn new(replica: u64) -> Self {
        let doc = LoroDoc::new();
        let _ = doc.set_peer_id(replica);
        Self { doc, next: 1 }
    }

    pub fn open(replica: u64, bytes: &[u8]) -> Result<Self, StoreError> {
        let mut out = Self::new(replica);
        out.import(bytes)?;
        Ok(out)
    }

    fn all(&self) -> LoroMap {
        self.doc.get_map(ALL)
    }

    /// Records a transaction as a suggestion by `author` at `at`, made
    /// against `store` as it is now, instead of applying it. It may
    /// replace text, insert, remove and retype blocks; any other
    /// operation, more than one text edit in one block, or a range not
    /// on text of the document is refused and nothing is recorded.
    pub fn record(
        &mut self,
        store: &Store,
        tx: &Transaction,
        author: &str,
        at: u64,
    ) -> Result<SuggestionId, StoreError> {
        if tx.ops.is_empty() || tx.ops.len() > MOST_SUGGESTED_EDITS {
            return Err(ModelError::Limit("suggested edits").into());
        }
        let doc = store.snapshot();
        let mut edits = Vec::with_capacity(tx.ops.len());
        let mut texts = Vec::new();
        for op in &tx.ops {
            edits.push(match op {
                Op::ReplaceText { id, range, with } => {
                    if texts.contains(id) {
                        return Err(ModelError::BadRange.into());
                    }
                    texts.push(*id);
                    let from = store.anchor(Position::new(*id, range.start));
                    let to = store.anchor(Position::new(*id, range.end));
                    let (Some(from), Some(to)) = (from, to) else {
                        return Err(ModelError::BadRange.into());
                    };
                    if range.start > range.end {
                        return Err(ModelError::BadRange.into());
                    }
                    Edit::Replace { from: from.encode(), to: to.encode(), with: with.text().into() }
                }
                Op::InsertBlock { parent, index, block } => {
                    let siblings = doc.children(*parent);
                    let after = index.checked_sub(1).and_then(|i| siblings.get(i).copied());
                    let kind = block.kind.as_str().to_owned();
                    Edit::Insert { parent: *parent, after, kind, text: block.text.text().into() }
                }
                Op::RemoveBlock { id } => Edit::Remove(*id),
                Op::SetKind { id, kind } => Edit::SetKind(*id, kind.as_str().to_owned()),
                _ => return Err(StoreError::Replication("not an edit a suggestion holds".into())),
            });
        }
        let id = SuggestionId(((self.doc.peer_id() as u128) << 64) | self.next as u128);
        self.next += 1;
        let written = (|| {
            let entry = self.all().insert_container(&hex(id.0), LoroMap::new())?;
            entry.insert("author", author)?;
            entry.insert("at", at as i64)?;
            entry.insert("status", "pending")?;
            let list = entry.insert_container("edits", LoroList::new())?;
            for edit in &edits {
                write_edit(&list.push_container(LoroMap::new())?, edit)?;
            }
            Ok::<_, loro::LoroError>(())
        })();
        written.map_err(replication)?;
        self.doc.commit();
        Ok(id)
    }

    /// Every suggestion, by ID, with its edits where they are now in
    /// `store`. Damaged entries are left out.
    pub fn suggestions(&self, store: &Store) -> Vec<Suggestion> {
        let LoroValue::Map(all) = self.all().get_deep_value() else { return Vec::new() };
        let mut out: Vec<Suggestion> = (all.iter())
            .filter_map(|(key, value)| read(SuggestionId(unhex(key)?), value, store))
            .collect();
        out.sort_by_key(|suggestion| suggestion.id);
        out
    }

    pub fn suggestion(&self, id: SuggestionId, store: &Store) -> Option<Suggestion> {
        self.suggestions(store).into_iter().find(|s| s.id == id)
    }

    /// The suggestions still waiting for an answer.
    pub fn pending(&self, store: &Store) -> Vec<Suggestion> {
        (self.suggestions(store).into_iter()).filter(|s| s.status == Status::Pending).collect()
    }

    /// The transaction that accepting a pending suggestion applies to
    /// `store` now. Fails when it is not pending or any of its text or
    /// blocks are gone.
    pub fn transaction(
        &self,
        id: SuggestionId,
        store: &mut Store,
    ) -> Result<Transaction, StoreError> {
        let suggestion = self.suggestion(id, store).ok_or_else(|| unknown(id))?;
        if suggestion.status != Status::Pending {
            return Err(StoreError::Replication("suggestion was answered".into()));
        }
        let doc = store.snapshot();
        let mut tx = Transaction::new(Intent::Command);
        for edit in suggestion.edits {
            tx.ops.push(match edit {
                Suggested::Replace { range: Some((from, to)), with } => {
                    if from.block != to.block || from.offset > to.offset {
                        return Err(ModelError::BadRange.into());
                    }
                    let with = InlineText::plain(&with);
                    Op::ReplaceText { id: from.block, range: from.offset..to.offset, with }
                }
                Suggested::Replace { range: None, .. } => return Err(ModelError::BadRange.into()),
                Suggested::Insert { parent, after, kind, text } => {
                    if let Some(parent) = parent {
                        doc.get(parent).ok_or(ModelError::UnknownBlock(parent))?;
                    }
                    let siblings = doc.children(parent);
                    let index = match after {
                        Some(after) => {
                            siblings.iter().position(|b| *b == after).map_or(0, |i| i + 1)
                        }
                        None => 0,
                    };
                    let block = BlockDraft::new(store.ids().next_id(), &kind)
                        .text(InlineText::plain(&text));
                    Op::InsertBlock { parent, index, block }
                }
                Suggested::Remove { block } => {
                    doc.get(block).ok_or(ModelError::UnknownBlock(block))?;
                    Op::RemoveBlock { id: block }
                }
                Suggested::SetKind { block, kind } => {
                    doc.get(block).ok_or(ModelError::UnknownBlock(block))?;
                    Op::SetKind { id: block, kind: BlockKind::new(&kind) }
                }
            });
        }
        Ok(tx)
    }

    /// Applies a pending suggestion to `store` as one undo step and
    /// marks it accepted. When it cannot be applied nothing changes,
    /// and it stays pending.
    pub fn accept(&mut self, id: SuggestionId, store: &mut Store) -> Result<Changes, StoreError> {
        let tx = self.transaction(id, store)?;
        let changes = store.apply(&tx, None)?;
        self.set_status(id, "accepted")?;
        Ok(changes)
    }

    /// Marks a pending suggestion rejected. The document is not touched.
    pub fn reject(&mut self, id: SuggestionId) -> Result<(), StoreError> {
        self.set_status(id, "rejected")
    }

    fn set_status(&mut self, id: SuggestionId, status: &str) -> Result<(), StoreError> {
        let Some(ValueOrContainer::Container(loro::Container::Map(entry))) =
            self.all().get(&hex(id.0))
        else {
            return Err(unknown(id));
        };
        if !matches!(entry.get("status"), Some(ValueOrContainer::Value(LoroValue::String(s))) if &*s == "pending")
        {
            return Err(StoreError::Replication("suggestion was answered".into()));
        }
        entry.insert("status", status).map_err(replication)?;
        self.doc.commit();
        Ok(())
    }

    pub fn export_snapshot(&self) -> Result<Vec<u8>, StoreError> {
        self.doc.export(ExportMode::Snapshot).map_err(replication)
    }

    pub fn version(&self) -> Vec<u8> {
        self.doc.oplog_vv().encode()
    }

    pub fn export_since(&self, version: &[u8]) -> Result<Vec<u8>, StoreError> {
        let version = VersionVector::decode(version).map_err(replication)?;
        self.doc.export(ExportMode::updates(&version)).map_err(replication)
    }

    pub fn import(&mut self, bytes: &[u8]) -> Result<(), StoreError> {
        self.doc.import(bytes).map_err(replication)?;
        let replica = self.doc.peer_id() as u128;
        if let LoroValue::Map(all) = self.all().get_deep_value() {
            for id in all.keys().filter_map(|key| unhex(key)) {
                if id >> 64 == replica {
                    self.next = self.next.max(id as u64 + 1);
                }
            }
        }
        Ok(())
    }
}

/// A suggested edit as it is written.
enum Edit {
    Replace { from: Vec<u8>, to: Vec<u8>, with: String },
    Insert { parent: Option<BlockId>, after: Option<BlockId>, kind: String, text: String },
    Remove(BlockId),
    SetKind(BlockId, String),
}

fn write_edit(map: &LoroMap, edit: &Edit) -> loro::LoroResult<()> {
    match edit {
        Edit::Replace { from, to, with } => {
            map.insert("op", "replace")?;
            map.insert("from", from.clone())?;
            map.insert("to", to.clone())?;
            map.insert("with", with.as_str())
        }
        Edit::Insert { parent, after, kind, text } => {
            map.insert("op", "insert")?;
            if let Some(parent) = parent {
                map.insert("parent", hex(parent.0))?;
            }
            if let Some(after) = after {
                map.insert("after", hex(after.0))?;
            }
            map.insert("kind", kind.as_str())?;
            map.insert("text", text.as_str())
        }
        Edit::Remove(block) => {
            map.insert("op", "remove")?;
            map.insert("block", hex(block.0))
        }
        Edit::SetKind(block, kind) => {
            map.insert("op", "kind")?;
            map.insert("block", hex(block.0))?;
            map.insert("kind", kind.as_str())
        }
    }
}

fn read(id: SuggestionId, value: &LoroValue, store: &Store) -> Option<Suggestion> {
    let LoroValue::Map(map) = value else { return None };
    let text = |key: &str| match map.get(key) {
        Some(LoroValue::String(s)) => Some(s.to_string()),
        _ => None,
    };
    let status = match text("status")?.as_str() {
        "pending" => Status::Pending,
        "accepted" => Status::Accepted,
        "rejected" => Status::Rejected,
        _ => return None,
    };
    let at = match map.get("at") {
        Some(LoroValue::I64(at)) => (*at).max(0) as u64,
        _ => 0,
    };
    let Some(LoroValue::List(items)) = map.get("edits") else { return None };
    let edits = items.iter().map(|item| read_edit(item, store)).collect::<Option<Vec<_>>>()?;
    Some(Suggestion { id, author: text("author")?, at, status, edits })
}

fn read_edit(value: &LoroValue, store: &Store) -> Option<Suggested> {
    let LoroValue::Map(map) = value else { return None };
    let text = |key: &str| match map.get(key) {
        Some(LoroValue::String(s)) => Some(s.to_string()),
        _ => None,
    };
    let block = |key: &str| text(key).and_then(|s| unhex(&s)).map(BlockId);
    Some(match text("op")?.as_str() {
        "replace" => {
            let place = |key: &str| match map.get(key) {
                Some(LoroValue::Binary(bytes)) => store.resolve(&store.decode_anchor(bytes)?),
                _ => None,
            };
            Suggested::Replace { range: place("from").zip(place("to")), with: text("with")? }
        }
        "insert" => Suggested::Insert {
            parent: block("parent"),
            after: block("after"),
            kind: text("kind")?,
            text: text("text")?,
        },
        "remove" => Suggested::Remove { block: block("block")? },
        "kind" => Suggested::SetKind { block: block("block")?, kind: text("kind")? },
        _ => return None,
    })
}

fn hex(value: u128) -> String {
    format!("{value:032x}")
}

fn unhex(key: &str) -> Option<u128> {
    (key.len() == 32).then(|| u128::from_str_radix(key, 16).ok()).flatten()
}

fn unknown(id: SuggestionId) -> StoreError {
    StoreError::Replication(format!("no suggestion {:032x}", id.0))
}
