// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Random primitive operations straight on the model, valid or not.

use std::sync::Arc;

use editor_model::{
    BlockDraft, BlockId, BlockKind, Document, InlineText, Mark, MarkKind, Op, PropValue,
};
use editor_qa::{PIECES, Rng, registry};

fn random_op(doc: &Document, rng: &mut Rng, next: &mut u128) -> Op {
    let flat = doc.flat();
    let any = |rng: &mut Rng| {
        if flat.is_empty() || rng.chance(5) { BlockId(999_999) } else { *rng.pick(&flat) }
    };
    let parent = |rng: &mut Rng| if rng.chance(40) { None } else { Some(any(rng)) };
    let kinds = ["paragraph", "heading", "code", "divider", "toggle", "unknown.kind"];
    match rng.below(9) {
        0 | 1 => {
            *next += 1;
            let parent = parent(rng);
            let index = rng.below(doc.children(parent).len() + 2);
            let count = rng.below(5);
            let text = InlineText::plain(&rng.text(PIECES, count));
            let block = BlockDraft::new(BlockId(*next), rng.pick(&kinds)).text(text);
            Op::InsertBlock { parent, index, block }
        }
        2 => Op::RemoveBlock { id: any(rng) },
        3 => {
            let parent = parent(rng);
            Op::MoveBlock { id: any(rng), parent, index: rng.below(doc.children(parent).len() + 1) }
        }
        4 => Op::SetKind { id: any(rng), kind: BlockKind::new(rng.pick(&kinds)) },
        5 => Op::SetProp {
            id: any(rng),
            key: "level".into(),
            value: rng.chance(80).then(|| PropValue::Int(rng.below(5) as i64)),
        },
        6 | 7 => {
            let id = any(rng);
            let len = doc.get(id).map_or(0, |b| b.content.len());
            let a = rng.below(len + 2);
            let b = rng.below(len + 2);
            let count = rng.below(3);
            let with = InlineText::plain(&rng.text(PIECES, count));
            Op::ReplaceText { id, range: a.min(b)..a.max(b), with }
        }
        _ => {
            let id = any(rng);
            let len = doc.get(id).map_or(0, |b| b.content.len());
            let a = rng.below(len + 1);
            let b = rng.below(len + 1);
            if rng.chance(50) {
                Op::AddMark { id, range: a.min(b)..a.max(b), mark: Mark::new(MarkKind::Bold, None) }
            } else {
                Op::RemoveMark { id, range: a.min(b)..a.max(b), kind: MarkKind::Bold }
            }
        }
    }
}

fn tree_ok(doc: &Document) {
    let flat = doc.flat();
    assert_eq!(flat.len(), doc.len());
    for id in flat {
        let block = doc.get(id).unwrap();
        for child in &block.children {
            assert_eq!(doc.parent(*child), Some(id));
        }
        if let editor_model::Content::Inline(inline) = &block.content {
            let total: usize = inline.runs().iter().map(|r| r.len).sum();
            assert_eq!(total, inline.len());
        }
    }
}

/// Any sequence of operations, valid or not, leaves a consistent tree;
/// a refused one leaves the document as it was.
#[test]
fn random_ops_keep_the_tree_consistent() {
    for seed in 1..=40 {
        let mut rng = Rng::new(seed);
        let mut doc = Document::new(registry());
        let mut next = 0u128;
        for _ in 0..400 {
            let op = random_op(&doc, &mut rng, &mut next);
            let before = doc.clone();
            match doc.apply(&op) {
                Ok(()) => assert!(doc.revision() > before.revision()),
                Err(_) => {
                    assert_eq!(
                        doc.flat(),
                        before.flat(),
                        "seed {seed}: refused {op:?} changed the tree"
                    );
                    for id in doc.flat() {
                        assert_eq!(doc.get(id), before.get(id), "seed {seed}: refused {op:?}");
                    }
                }
            }
            tree_ok(&doc);
        }
    }
}

/// A snapshot taken before an edit is unchanged by it.
#[test]
fn snapshots_are_immutable() {
    let mut rng = Rng::new(7);
    let mut doc = Document::new(Arc::new(editor_blocks::standard_registry()));
    let mut next = 0u128;
    let mut kept = Vec::new();
    for step in 0..300 {
        if step % 30 == 0 {
            kept.push((doc.clone(), editor_qa::fingerprint(&doc)));
        }
        let op = random_op(&doc, &mut rng, &mut next);
        let _ = doc.apply(&op);
    }
    for (snapshot, print) in kept {
        assert_eq!(editor_qa::fingerprint(&snapshot), print);
    }
}

/// Revisions move only on the path from an edited block to the root.
#[test]
fn an_edit_bumps_only_its_path() {
    let mut doc = Document::new(registry());
    let ids: Vec<BlockId> = (1..=4).map(BlockId).collect();
    doc.apply(&Op::InsertBlock {
        parent: None,
        index: 0,
        block: BlockDraft::new(ids[0], "paragraph"),
    })
    .unwrap();
    doc.apply(&Op::InsertBlock {
        parent: Some(ids[0]),
        index: 0,
        block: BlockDraft::new(ids[1], "paragraph"),
    })
    .unwrap();
    doc.apply(&Op::InsertBlock {
        parent: None,
        index: 1,
        block: BlockDraft::new(ids[2], "paragraph"),
    })
    .unwrap();
    doc.apply(&Op::InsertBlock {
        parent: Some(ids[1]),
        index: 0,
        block: BlockDraft::new(ids[3], "paragraph"),
    })
    .unwrap();
    let before: Vec<u64> = ids.iter().map(|id| doc.rev(*id)).collect();
    let with = InlineText::plain("x");
    doc.apply(&Op::ReplaceText { id: ids[3], range: 0..0, with }).unwrap();
    assert!(doc.rev(ids[3]) > before[3]);
    assert!(doc.rev(ids[1]) > before[1]);
    assert!(doc.rev(ids[0]) > before[0]);
    assert_eq!(doc.rev(ids[2]), before[2]);
}
