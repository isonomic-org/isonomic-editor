// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! `BlockSpec::duplicate` (B25): a pasted or duplicated block of an
//! app's type has what must not exist twice cleared; the block it came
//! from keeps it; a hook that panics leaves the copy as it was.

use editor_blocks::{BlockSpec, Specs};
use editor_commands as cmd;
use editor_model::*;

const POLL: &str = "acme.poll";

#[derive(Clone, Copy, PartialEq)]
enum Hook {
    Clears,
    Panics,
    /// Adds more than a block may hold, and meddles with `$version`.
    Overfills,
}

struct Poll(Hook);

impl BlockSpec for Poll {
    fn name(&self) -> &'static str {
        POLL
    }

    fn schema(&self) -> BlockSchema {
        let votes = PropDef::new("votes", PropType::Int, PropValue::Int(0));
        BlockSchema::new(POLL, ContentKind::Inline, ChildPolicy::Any).prop(votes)
    }

    fn duplicate(&self, props: &mut Props) {
        match self.0 {
            Hook::Panics => panic!("the hook fails on purpose"),
            Hook::Overfills => {
                props.insert(
                    "huge".into(),
                    PropValue::Text("x".repeat(Limits::default().text_bytes + 1)),
                );
            }
            Hook::Clears => {}
        }
        props.remove("votes");
        props.remove("outside_id");
        props.remove("$version");
        props.insert("$other".into(), PropValue::Int(1));
    }
}

fn doc(hook: Hook) -> (Document, BlockId) {
    let specs = Specs::with(vec![Box::new(Poll(hook))]).unwrap();
    let mut doc = Document::new(specs.registry());
    let poll = BlockDraft::new(BlockId(1), POLL)
        .text(InlineText::plain("Lunch?"))
        .prop("votes", 12_i64)
        .prop("outside_id", "x-1")
        .prop("question", "kept")
        .prop("$version", 1_i64);
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block: poll }).unwrap();
    (doc, BlockId(1))
}

fn apply(doc: &mut Document, tx: &Transaction) {
    for op in &tx.ops {
        doc.apply(op).unwrap();
    }
}

fn copies(doc: &Document, of: BlockId) -> Vec<Props> {
    doc.flat()
        .into_iter()
        .filter(|id| *id != of)
        .filter_map(|id| doc.get(id))
        .filter(|block| block.kind.is(POLL))
        .map(|block| block.props.clone())
        .collect()
}

#[test]
fn a_duplicated_block_has_what_must_not_exist_twice_cleared() {
    let (mut doc, poll) = doc(Hook::Clears);
    let mut ids = SeqIds::new(2);
    let tx = cmd::duplicate_blocks(&doc, &Selection::Blocks(vec![poll]), &mut ids).unwrap();
    apply(&mut doc, &tx);
    let copy = copies(&doc, poll);
    assert_eq!(copy.len(), 1);
    assert_eq!(copy[0].get("votes"), None);
    assert_eq!(copy[0].get("outside_id"), None);
    assert_eq!(copy[0].get("question"), Some(&PropValue::Text("kept".into())));
    assert_eq!(
        doc.get(poll).unwrap().props.get("votes"),
        Some(&PropValue::Int(12)),
        "the original keeps it"
    );
}

#[test]
fn a_pasted_block_has_it_cleared_too() {
    let (mut doc, poll) = doc(Hook::Clears);
    // Two blocks paste as blocks, into an empty paragraph after them.
    for (index, id) in [(1, BlockId(5)), (2, BlockId(6))] {
        let block = BlockDraft::new(id, kinds::PARAGRAPH).text(InlineText::plain("p"));
        doc.apply(&Op::InsertBlock { parent: None, index, block }).unwrap();
    }
    let blocks = Selection::Blocks(vec![poll, BlockId(5)]);
    let fragment = cmd::copy_fragment(&doc, &blocks).unwrap();
    let mut ids = SeqIds::new(2);
    let at = Selection::caret(BlockId(6), 1);
    let tx = cmd::insert_fragment(&doc, &at, &fragment, &mut ids).unwrap();
    apply(&mut doc, &tx);
    let copy = copies(&doc, poll);
    assert_eq!(copy.len(), 1);
    assert_eq!(copy[0].get("votes"), None);
    assert_eq!(copy[0].get("question"), Some(&PropValue::Text("kept".into())));
    assert_eq!(doc.get(poll).unwrap().props.get("votes"), Some(&PropValue::Int(12)));
}

#[test]
fn a_hook_that_panics_leaves_the_copy_as_it_was() {
    let (mut doc, poll) = doc(Hook::Panics);
    let mut ids = SeqIds::new(2);
    let tx = cmd::duplicate_blocks(&doc, &Selection::Blocks(vec![poll]), &mut ids).unwrap();
    apply(&mut doc, &tx);
    let copy = copies(&doc, poll);
    assert_eq!(copy.len(), 1);
    assert_eq!(copy[0].get("votes"), Some(&PropValue::Int(12)));
}

#[test]
fn the_editors_own_keys_stay_and_a_copy_past_a_limit_goes_in_as_it_was() {
    let (mut doc, poll) = doc(Hook::Clears);
    let mut ids = SeqIds::new(2);
    let tx = cmd::duplicate_blocks(&doc, &Selection::Blocks(vec![poll]), &mut ids).unwrap();
    apply(&mut doc, &tx);
    let copy = copies(&doc, poll);
    assert_eq!(copy[0].get("$version"), Some(&PropValue::Int(1)), "kept");
    assert_eq!(copy[0].get("$other"), None, "not added");

    let (mut doc, poll) = self::doc(Hook::Overfills);
    let tx = cmd::duplicate_blocks(&doc, &Selection::Blocks(vec![poll]), &mut ids).expect("a copy");
    apply(&mut doc, &tx);
    let copy = copies(&doc, poll);
    assert_eq!(copy.len(), 1);
    assert_eq!(copy[0].get("votes"), Some(&PropValue::Int(12)), "unchanged");
    assert_eq!(copy[0].get("huge"), None);
}

#[test]
fn a_nested_copy_and_a_copy_from_the_typed_payload_are_cleared() {
    let (mut doc, poll) = doc(Hook::Clears);
    // A paragraph holding the poll; duplicating the paragraph copies both.
    let holder = BlockDraft::new(BlockId(9), kinds::PARAGRAPH).text(InlineText::plain("holder"));
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block: holder }).unwrap();
    doc.apply(&Op::MoveBlock { id: poll, parent: Some(BlockId(9)), index: 0 }).unwrap();
    let mut ids = SeqIds::new(2);
    let tx = cmd::duplicate_blocks(&doc, &Selection::Blocks(vec![BlockId(9)]), &mut ids).unwrap();
    apply(&mut doc, &tx);
    let copy = copies(&doc, poll);
    assert_eq!(copy.len(), 1);
    assert_eq!(copy[0].get("votes"), None);

    // The payload another app put on the clipboard: canonical JSON.
    let fragment = cmd::copy_fragment(&doc, &Selection::Blocks(vec![BlockId(9)])).unwrap();
    let json = editor_formats::to_json_string(&fragment);
    let (mut target, _) = self::doc(Hook::Clears);
    let read =
        editor_formats::from_json(&json, target.registry().clone(), Limits::default()).unwrap();
    let at = Selection::caret(BlockId(1), 6);
    let tx = cmd::insert_fragment(&target, &at, &read, &mut SeqIds::new(6)).unwrap();
    apply(&mut target, &tx);
    let copy = copies(&target, BlockId(1));
    assert_eq!(copy.len(), 1);
    assert_eq!(copy[0].get("votes"), None);
    assert_eq!(copy[0].get("question"), Some(&PropValue::Text("kept".into())));
}
