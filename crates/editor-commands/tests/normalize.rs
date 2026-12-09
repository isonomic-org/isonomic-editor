// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The normalization pass on its own, against hand-built documents.

use std::sync::Arc;

use editor_commands::normalize;
use editor_model::*;

const LIST: &str = "test.list";
const ITEM: &str = "test.item";
const UNKNOWN: &str = "test.unknown";

fn registry() -> Arc<Registry> {
    let mut registry = Registry::new();
    let only = |kind: &str| ChildPolicy::Only(vec![BlockKind::new(kind)]);
    registry
        .register(BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any))
        .unwrap();
    registry
        .register(BlockSchema::new(kinds::HEADING, ContentKind::Inline, ChildPolicy::None))
        .unwrap();
    registry
        .register(BlockSchema::new(kinds::CODE, ContentKind::Plain, ChildPolicy::None))
        .unwrap();
    registry
        .register(BlockSchema::new(kinds::DIVIDER, ContentKind::None, ChildPolicy::None))
        .unwrap();
    registry.register(BlockSchema::new(LIST, ContentKind::None, only(ITEM))).unwrap();
    registry.register(BlockSchema::new(ITEM, ContentKind::Inline, only(LIST))).unwrap();
    Arc::new(registry)
}

/// A document under construction, with every block it was given
/// recorded as touched.
struct Case {
    doc: Document,
    ids: SeqIds,
    changes: Changes,
}

impl Case {
    fn new() -> Self {
        Self::over(Document::new(registry()))
    }

    fn over(doc: Document) -> Self {
        Self { doc, ids: SeqIds::new(7), changes: Changes::default() }
    }

    fn apply(&mut self, op: Op) {
        self.doc.apply(&op).unwrap();
        self.changes.record(&op);
    }

    /// Appends a block of `kind` under `parent`.
    fn add(&mut self, parent: Option<BlockId>, kind: &str) -> BlockId {
        let id = self.ids.next_id();
        let index = self.doc.children(parent).len();
        self.apply(Op::InsertBlock { parent, index, block: BlockDraft::new(id, kind) });
        id
    }

    fn repairs(&mut self) -> Vec<Op> {
        normalize(&self.doc, &self.changes, &mut self.ids)
    }

    /// Runs one pass and applies what it asks for.
    fn repair(&mut self) -> Vec<Op> {
        let ops = self.repairs();
        for op in &ops {
            self.apply(op.clone());
        }
        ops
    }

    fn kinds_at(&self, parent: Option<BlockId>) -> Vec<&str> {
        let ids = self.doc.children(parent);
        ids.iter().map(|id| self.doc.get(*id).unwrap().kind.as_str()).collect()
    }
}

fn violations(doc: &Document) -> Vec<String> {
    let mut out = Vec::new();
    match doc.root().last().and_then(|id| doc.get(*id)) {
        None => out.push("no blocks".to_owned()),
        Some(last) if !last.content.has_text() => out.push("last block has no text".to_owned()),
        Some(_) => {}
    }
    for id in doc.flat() {
        let block = doc.get(id).unwrap();
        if let Some(parent) = doc.parent(id).and_then(|parent| doc.get(parent))
            && !doc.registry().allows_child(&parent.kind, &block.kind)
        {
            out.push(format!("{} under {}", block.kind.as_str(), parent.kind.as_str()));
        }
    }
    out
}

#[test]
fn an_empty_document_gets_exactly_one_paragraph() {
    let mut case = Case::new();
    let ops = case.repair();
    assert_eq!(ops.len(), 1);
    assert!(matches!(&ops[0], Op::InsertBlock { parent: None, index: 0, block }
        if block.kind.is(kinds::PARAGRAPH) && block.text.is_empty()));
    assert_eq!(case.kinds_at(None), [kinds::PARAGRAPH]);
    assert_eq!(case.repairs(), [], "the second pass has nothing to do");
}

#[test]
fn a_valid_document_needs_nothing_and_takes_no_id() {
    let mut case = Case::new();
    let top = case.add(None, kinds::PARAGRAPH);
    let nested = case.add(Some(top), kinds::PARAGRAPH);
    case.add(Some(nested), kinds::HEADING);
    case.add(Some(top), kinds::DIVIDER);
    let list = case.add(None, LIST);
    let item = case.add(Some(list), ITEM);
    case.add(Some(item), LIST);
    case.add(None, kinds::DIVIDER);
    case.add(None, kinds::CODE);
    assert_eq!(violations(&case.doc), [] as [String; 0]);
    let next = case.ids.clone().next_id();
    assert_eq!(case.repairs(), []);
    assert_eq!(case.repairs(), []);
    assert_eq!(case.ids.next_id(), next, "a pass that repairs nothing uses no ID");
}

#[test]
fn a_document_ending_without_text_gains_a_paragraph_once() {
    // A block of an unknown type keeps its text, but it is not text
    // the editor edits, so a paragraph follows it too.
    for kind in [kinds::DIVIDER, LIST, UNKNOWN] {
        let mut case = Case::new();
        case.add(None, kinds::PARAGRAPH);
        case.add(None, kind);
        let ops = case.repair();
        assert_eq!(ops.len(), 1, "{kind}");
        assert_eq!(case.kinds_at(None), [kinds::PARAGRAPH, kind, kinds::PARAGRAPH]);
        assert_eq!(case.repairs(), [], "{kind}");
    }
}

#[test]
fn plain_text_and_rich_text_blocks_may_end_a_document() {
    for kind in [kinds::CODE, kinds::HEADING, ITEM] {
        let mut case = Case::new();
        case.add(None, kinds::DIVIDER);
        case.add(None, kind);
        assert_eq!(case.repairs(), [], "{kind}");
    }
}

#[test]
fn illegal_children_follow_their_parent_in_order_with_what_they_hold() {
    let mut case = Case::new();
    let heading = case.add(None, kinds::HEADING);
    let a = case.add(Some(heading), kinds::PARAGRAPH);
    let a1 = case.add(Some(a), kinds::PARAGRAPH);
    let b = case.add(Some(heading), kinds::DIVIDER);
    let c = case.add(Some(heading), kinds::PARAGRAPH);
    let tail = case.add(None, kinds::PARAGRAPH);
    let before = case.doc.len();
    let ops = case.repair();
    assert!(ops.iter().all(|op| matches!(op, Op::MoveBlock { .. })), "{ops:?}");
    assert_eq!(case.doc.root(), [heading, a, b, c, tail]);
    assert_eq!(case.doc.children(Some(a)), [a1]);
    assert_eq!(case.doc.len(), before, "nothing is deleted or added");
    assert_eq!(case.repairs(), []);
}

#[test]
fn a_lift_continues_until_a_parent_accepts_the_block() {
    let mut case = Case::new();
    let outer = case.add(None, kinds::PARAGRAPH);
    let list = case.add(Some(outer), LIST);
    let item = case.add(Some(list), ITEM);
    let inner = case.add(Some(item), LIST);
    let stray = case.add(Some(inner), kinds::PARAGRAPH);
    let after = case.add(Some(outer), kinds::PARAGRAPH);
    case.repair();
    // The paragraph fits neither list nor the item between them; the
    // first block that takes it is the outer paragraph.
    assert_eq!(case.doc.children(Some(outer)), [list, stray, after]);
    assert_eq!(case.doc.children(Some(inner)), []);
    assert_eq!(violations(&case.doc), [] as [String; 0]);
    assert_eq!(case.repairs(), []);
}

#[test]
fn a_misplaced_block_inside_a_misplaced_block_keeps_document_order() {
    let mut case = Case::new();
    let divider = case.add(None, kinds::DIVIDER);
    let heading = case.add(Some(divider), kinds::HEADING);
    let child = case.add(Some(heading), kinds::PARAGRAPH);
    let sibling = case.add(Some(divider), kinds::PARAGRAPH);
    case.repair();
    assert_eq!(case.doc.root(), [divider, heading, child, sibling]);
    assert_eq!(violations(&case.doc), [] as [String; 0]);
    assert_eq!(case.repairs(), []);
}

#[test]
fn a_lifted_block_without_text_at_the_end_is_followed_by_a_paragraph_in_one_pass() {
    let mut case = Case::new();
    let heading = case.add(None, kinds::HEADING);
    let divider = case.add(Some(heading), kinds::DIVIDER);
    let ops = case.repair();
    assert_eq!(ops.len(), 2);
    assert_eq!(case.doc.root()[..2], [heading, divider]);
    assert_eq!(case.kinds_at(None), [kinds::HEADING, kinds::DIVIDER, kinds::PARAGRAPH]);
    assert_eq!(case.repairs(), []);
}

#[test]
fn a_lifted_text_block_at_the_end_needs_no_extra_paragraph() {
    let mut case = Case::new();
    let divider = case.add(None, kinds::DIVIDER);
    let text = case.add(Some(divider), kinds::PARAGRAPH);
    let ops = case.repair();
    assert_eq!(ops, [Op::MoveBlock { id: text, parent: None, index: 1 }]);
    assert_eq!(case.repairs(), []);
}

#[test]
fn unknown_parents_keep_their_children_and_unknown_blocks_keep_their_place() {
    let mut case = Case::new();
    let unknown = case.add(None, UNKNOWN);
    case.add(Some(unknown), kinds::HEADING);
    case.add(Some(unknown), kinds::DIVIDER);
    let nested = case.add(Some(unknown), UNKNOWN);
    case.add(Some(nested), ITEM);
    let host = case.add(None, kinds::PARAGRAPH);
    case.add(Some(host), UNKNOWN);
    assert_eq!(case.repairs(), []);
}

#[test]
fn a_change_of_type_is_judged_by_the_new_type() {
    let mut case = Case::new();
    let parent = case.add(None, kinds::PARAGRAPH);
    let child = case.add(Some(parent), kinds::PARAGRAPH);
    case.add(None, kinds::PARAGRAPH);
    case.changes = Changes::default();
    assert_eq!(case.repairs(), []);
    case.apply(Op::SetKind { id: parent, kind: BlockKind::new(kinds::HEADING) });
    assert_eq!(case.repair(), [Op::MoveBlock { id: child, parent: None, index: 1 }]);
    // Back to a type that takes children: the lifted block stays out.
    case.apply(Op::SetKind { id: parent, kind: BlockKind::new(kinds::PARAGRAPH) });
    assert_eq!(case.repairs(), []);
}

#[test]
fn changes_that_name_missing_blocks_are_harmless() {
    let mut case = Case::new();
    let kept = case.add(None, kinds::PARAGRAPH);
    let gone = case.add(Some(kept), kinds::PARAGRAPH);
    case.add(Some(gone), kinds::PARAGRAPH);
    case.apply(Op::RemoveBlock { id: gone });
    case.changes.moved.push(BlockId(u128::MAX));
    case.changes.changed.push(BlockId(0));
    case.changes.changed.push(kept);
    case.changes.added.push(kept);
    assert_eq!(case.repairs(), []);
}

#[test]
fn the_same_input_gives_the_same_repairs() {
    let build = || {
        let mut case = Case::new();
        let heading = case.add(None, kinds::HEADING);
        for kind in [kinds::PARAGRAPH, LIST, kinds::DIVIDER, ITEM] {
            let child = case.add(Some(heading), kind);
            case.add(Some(child), kinds::PARAGRAPH);
        }
        case
    };
    let (mut one, mut two) = (build(), build());
    // The order blocks are reported in does not matter.
    two.changes.added.reverse();
    let ops = one.repairs();
    assert!(!ops.is_empty());
    assert_eq!(ops, two.repairs());
}

#[test]
fn a_full_document_degrades_instead_of_failing() {
    let limits = Limits { blocks: 2, ..Limits::default() };
    let mut case = Case::over(Document::with_limits(registry(), limits));
    case.add(None, kinds::PARAGRAPH);
    case.add(None, kinds::DIVIDER);
    assert_eq!(case.repairs(), [], "no room for a last paragraph, so none is asked for");
}

#[test]
fn the_deepest_allowed_block_can_still_be_lifted() {
    let limits = Limits { depth: 6, ..Limits::default() };
    let mut case = Case::over(Document::with_limits(registry(), limits));
    let mut parent = None;
    for _ in 0..4 {
        parent = Some(case.add(parent, kinds::PARAGRAPH));
    }
    let heading = case.add(parent, kinds::HEADING);
    let stray = case.add(Some(heading), kinds::PARAGRAPH);
    assert_eq!(case.doc.depth(stray), 6);
    case.repair();
    assert_eq!(case.doc.children(parent), [heading, stray]);
    assert_eq!(case.repairs(), []);
}

/// A small fixed-seed generator; no randomness leaves this file.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

#[test]
fn any_tree_is_valid_after_one_pass_and_stable_after_that() {
    let palette = [kinds::PARAGRAPH, kinds::HEADING, kinds::DIVIDER, kinds::CODE, LIST, ITEM];
    for seed in 1..=200u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut case = Case::new();
        let mut all: Vec<BlockId> = Vec::new();
        for _ in 0..rng.below(40) {
            let parent = match rng.below(all.len() + 1) {
                0 => None,
                n => Some(all[n - 1]),
            };
            let kind = match rng.below(palette.len() + 1) {
                n if n < palette.len() => palette[n],
                _ => UNKNOWN,
            };
            if case.doc.depth(parent.unwrap_or(BlockId(0))) < case.doc.limits().depth {
                all.push(case.add(parent, kind));
            }
        }
        let mut before = case.doc.flat();
        let ops = case.repair();
        let extra = ops.iter().filter(|op| matches!(op, Op::InsertBlock { .. })).count();
        assert!(extra <= 1, "seed {seed}");
        assert_eq!(violations(&case.doc), [] as [String; 0], "seed {seed}");
        assert_eq!(case.repairs(), [], "seed {seed}");
        let mut after = case.doc.flat();
        after.truncate(after.len() - extra);
        before.sort();
        after.sort();
        assert_eq!(before, after, "seed {seed}: every block survives");
    }
}
