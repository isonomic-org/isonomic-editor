// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use editor_blocks::{normalizer, standard_registry};
use editor_commands as cmd;
use editor_model::{
    BlockDraft, BlockId, Document, IdSource as _, InlineText, Intent, Limits, MarkKind, Op,
    Position, Props, Registry, Selection, Transaction, is_grapheme_boundary, kinds, prev_grapheme,
};
use editor_store::Store;

use crate::{PIECES, Rng};

pub fn registry() -> Arc<Registry> {
    Arc::new(standard_registry())
}

/// A headless editing session: a store, a selection and a clipboard.
pub struct Session {
    pub store: Store,
    pub selection: Selection,
    pub clipboard: Option<Document>,
}

/// Ops that put `count` top-level paragraphs in a document, each with
/// its own text.
pub fn flat_paragraphs(store: &mut Store, count: usize) -> Transaction {
    let mut tx = Transaction::new(Intent::Command);
    for index in 0..count {
        let id = store.ids().next_id();
        let text = InlineText::plain(&format!("Paragraph {index} with some words"));
        let block = BlockDraft::new(id, kinds::PARAGRAPH).text(text);
        tx.ops.push(Op::InsertBlock { parent: None, index, block });
    }
    tx
}

impl Session {
    /// A document with one empty paragraph, which is no undo step.
    pub fn new(replica: u64) -> Self {
        Self::with_limits(replica, Limits::default())
    }

    pub fn with_limits(replica: u64, limits: Limits) -> Self {
        let mut store = Store::with_limits(registry(), replica, limits);
        store.set_normalizer(normalizer());
        let first = store.ids().next_id();
        let block = BlockDraft::new(first, kinds::PARAGRAPH);
        let tx =
            Transaction::new(Intent::Command).op(Op::InsertBlock { parent: None, index: 0, block });
        store.apply_unrecorded(&tx).expect("first block");
        Self { store, selection: Selection::caret(first, 0), clipboard: None }
    }

    /// Another replica that starts from this one's saved bytes.
    pub fn join(&self, replica: u64) -> Self {
        self.join_with_limits(replica, Limits::default())
    }

    /// Another replica that starts from this one's saved bytes, opened
    /// under `limits`.
    pub fn join_with_limits(&self, replica: u64, limits: Limits) -> Self {
        let bytes = self.store.export_snapshot().expect("export");
        let mut store = Store::open_with_limits(registry(), replica, &bytes, limits).expect("open");
        store.set_normalizer(normalizer());
        let first = store.snapshot().root()[0];
        Self { store, selection: Selection::caret(first, 0), clipboard: None }
    }

    pub fn doc(&self) -> Document {
        self.store.snapshot()
    }

    /// Applies a command's transaction; `false` when there was none or
    /// the store refused it.
    pub fn run(&mut self, tx: Option<Transaction>) -> bool {
        let Some(tx) = tx else { return false };
        if self.store.apply(&tx, Some(&self.selection)).is_err() {
            return false;
        }
        if let Some(selection) = tx.selection {
            self.selection = selection;
        }
        true
    }

    pub fn type_text(&mut self, text: &str) {
        for grapheme in unicode_chunks(text) {
            let doc = self.doc();
            self.run(cmd::insert_text(&doc, &self.selection, grapheme, None));
            let doc = self.doc();
            let rule = cmd::input_rule(&doc, &self.selection, self.store.ids());
            self.run(rule);
        }
    }

    pub fn undo(&mut self) -> bool {
        let Some(undone) = self.store.undo() else { return false };
        if let Some(selection) = undone.selection {
            self.selection = selection;
        }
        self.settle();
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(redone) = self.store.redo() else { return false };
        if let Some(selection) = redone.selection {
            self.selection = selection;
        }
        self.settle();
        true
    }

    /// Puts the selection back on text that exists, after a remote
    /// change or an undo moved things away from under it.
    pub fn settle(&mut self) {
        let doc = self.doc();
        let ok = match &self.selection {
            Selection::Text { anchor, head } => [anchor, head].iter().all(|at| valid(&doc, at)),
            Selection::Blocks(blocks) => blocks.iter().all(|id| doc.contains(*id)),
            Selection::Cells { table, .. } => doc.contains(*table),
            Selection::CellText { .. } => {
                cmd::keep_selection(&doc, &doc, &self.selection).as_ref() == Some(&self.selection)
            }
            _ => false,
        };
        if !ok {
            let first = text_blocks(&doc).first().copied();
            self.selection = Selection::caret(first.expect("a text block"), 0);
        }
    }

    /// A random position on a grapheme boundary in a random text block.
    pub fn random_position(&self, rng: &mut Rng) -> Position {
        let doc = self.doc();
        let blocks = text_blocks(&doc);
        let id = *rng.pick(&blocks);
        let text = doc.get(id).map(|b| b.content.text().to_owned()).unwrap_or_default();
        let mut offset = rng.below(text.len() + 1);
        while !is_grapheme_boundary(&text, offset) {
            offset = prev_grapheme(&text, offset);
        }
        Position::new(id, offset)
    }

    /// Picks a random selection: a caret, a range in one block, or a
    /// range across blocks.
    pub fn random_selection(&mut self, rng: &mut Rng) {
        let anchor = self.random_position(rng);
        let head = if rng.chance(50) {
            anchor
        } else if rng.chance(50) {
            let text = self.doc().get(anchor.block).unwrap().content.text().to_owned();
            let mut end = rng.below(text.len() + 1);
            while !is_grapheme_boundary(&text, end) {
                end = prev_grapheme(&text, end);
            }
            Position::new(anchor.block, end)
        } else {
            self.random_position(rng)
        };
        self.selection = Selection::Text { anchor, head };
    }

    /// One random thing a person might do. Returns its name.
    pub fn act(&mut self, rng: &mut Rng) -> &'static str {
        self.settle();
        if rng.chance(60) {
            self.random_selection(rng);
        }
        let doc = self.doc();
        let sel = self.selection.clone();
        let roll = rng.below(100);
        let (name, tx) = match roll {
            0..=29 => {
                let count = 1 + rng.below(4);
                let text = rng.text(PIECES, count);
                self.type_text(&text);
                return "type";
            }
            30..=39 => ("backspace", cmd::delete_backward(&doc, &sel, cmd::Unit::Grapheme)),
            40..=44 => ("delete", cmd::delete_forward(&doc, &sel, cmd::Unit::Word)),
            45..=54 => ("enter", cmd::split_block(&doc, &sel, self.store.ids())),
            55..=59 => ("indent", cmd::indent(&doc, &sel)),
            60..=62 => ("outdent", cmd::outdent(&doc, &sel)),
            63..=64 => ("move up", cmd::move_up(&doc, &sel)),
            65..=66 => ("move down", cmd::move_down(&doc, &sel)),
            67..=71 => {
                let kind = *rng.pick(&[MarkKind::Bold, MarkKind::Italic, MarkKind::Code]);
                ("mark", cmd::toggle_mark(&doc, &sel, kind, None))
            }
            72..=76 => {
                let kind = *rng.pick(&[
                    kinds::PARAGRAPH,
                    kinds::HEADING,
                    kinds::BULLETED,
                    kinds::TODO,
                    kinds::QUOTE,
                    kinds::CODE,
                    kinds::TOGGLE,
                    kinds::DIVIDER,
                ]);
                ("convert", cmd::convert_block(&doc, &sel, kind, &Props::new()))
            }
            77..=80 => {
                self.clipboard = cmd::copy_fragment(&doc, &sel).or(self.clipboard.take());
                return "copy";
            }
            81..=85 => match self.clipboard.clone() {
                Some(fragment) => {
                    ("paste", cmd::insert_fragment(&doc, &sel, &fragment, self.store.ids()))
                }
                None => ("paste", None),
            },
            86..=87 => ("delete selection", cmd::delete_selection(&doc, &sel)),
            88..=93 => {
                self.undo();
                return "undo";
            }
            _ => {
                self.redo();
                return "redo";
            }
        };
        self.run(tx);
        name
    }
}

fn valid(doc: &Document, at: &Position) -> bool {
    doc.get(at.block).is_some_and(|block| {
        block.content.has_text() && is_grapheme_boundary(block.content.text(), at.offset)
    })
}

fn text_blocks(doc: &Document) -> Vec<BlockId> {
    doc.flat().into_iter().filter(|id| doc.get(*id).is_some_and(|b| b.content.has_text())).collect()
}

/// Splits text into the pieces a person types one at a time: one
/// grapheme each.
fn unicode_chunks(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let next = editor_model::next_grapheme(text, at);
        out.push(&text[at..next]);
        at = next;
    }
    out
}

/// Exchanges everything two replicas lack, twice, so that repairs one
/// makes after importing reach the other.
pub fn sync(a: &mut Session, b: &mut Session) {
    for _ in 0..2 {
        let to_b = a.store.export_since(&b.store.version()).expect("export");
        let to_a = b.store.export_since(&a.store.version()).expect("export");
        b.store.import(&to_b).expect("import");
        a.store.import(&to_a).expect("import");
    }
    a.settle();
    b.settle();
}

/// Syncs every pair until no replica learns anything more.
pub fn sync_all(sessions: &mut [Session]) {
    for _ in 0..4 {
        for i in 0..sessions.len() {
            for j in i + 1..sessions.len() {
                let (left, right) = sessions.split_at_mut(j);
                sync(&mut left[i], &mut right[0]);
            }
        }
        let versions: Vec<Vec<u8>> = sessions.iter().map(|s| s.store.version()).collect();
        if versions.windows(2).all(|pair| pair[0] == pair[1]) {
            break;
        }
    }
}
