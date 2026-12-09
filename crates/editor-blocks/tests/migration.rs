// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Versions of an app's block type (B28): a block written under an
//! older version reads through the type's migration, is not written
//! back when read, and is upgraded by the first edit that sets one of
//! its properties or tunes.

use std::sync::Arc;

use editor_blocks::{BlockSpec, Specs};
use editor_commands as cmd;
use editor_model::*;

/// Version 2 of a poll calls version 1's `count` `votes`.
struct Poll {
    panics: bool,
}

impl BlockSpec for Poll {
    fn name(&self) -> &'static str {
        "acme.poll"
    }

    fn schema(&self) -> BlockSchema {
        let mut schema = BlockSchema::new("acme.poll", ContentKind::Inline, ChildPolicy::None)
            .prop(PropDef::new("votes", PropType::Int, PropValue::Int(0)));
        schema.version = 2;
        schema
    }

    fn migrate(&self, from: u32, mut props: Props) -> Props {
        assert!(!self.panics, "a migration that fails");
        if from < 2
            && !props.contains_key("votes")
            && let Some(count) = props.get("count").cloned()
        {
            props.insert("votes".into(), count);
        }
        props
    }
}

fn doc(panics: bool, props: &[(&str, PropValue)]) -> Document {
    let specs = Specs::with(vec![Box::new(Poll { panics })]).unwrap();
    let mut doc = Document::new(specs.registry());
    let mut block = BlockDraft::new(BlockId(1), "acme.poll");
    for (key, value) in props {
        block = block.prop(key, value.clone());
    }
    doc.import(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
    doc
}

fn apply(doc: &mut Document, tx: Transaction) {
    for op in &tx.ops {
        doc.apply(op).unwrap();
    }
}

#[test]
fn an_older_block_reads_through_the_migration_and_is_not_written_back() {
    let doc = doc(false, &[("count", PropValue::Int(3))]);
    let read = doc.block_ref(BlockId(1)).unwrap();
    assert_eq!(read.prop("votes"), Some(&PropValue::Int(3)));
    assert!(!read.stored().contains_key("votes"), "reading writes nothing");
    assert_eq!(stored_version(read.stored()), 1);
}

#[test]
fn the_first_edit_writes_the_upgrade() {
    let mut doc = doc(false, &[("count", PropValue::Int(3))]);
    let ops = doc.upgrade_ops(BlockId(1));
    let keys: Vec<&str> = ops
        .iter()
        .filter_map(|op| match op {
            Op::SetProp { key, .. } => Some(key.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(keys, ["votes", VERSION_KEY]);
    let tune = Some(PropValue::Text("blue".into()));
    let tx = cmd::set_tune(&doc, &Selection::Blocks(vec![BlockId(1)]), "background", tune).unwrap();
    apply(&mut doc, tx);
    let block = doc.get(BlockId(1)).unwrap();
    assert_eq!(block.props.get("votes"), Some(&PropValue::Int(3)));
    assert_eq!(block.props.get("count"), Some(&PropValue::Int(3)), "dropped keys stay");
    assert_eq!(stored_version(&block.props), 2);
    assert!(doc.migrated(BlockId(1)).is_none() && doc.upgrade_ops(BlockId(1)).is_empty());
    // An edit of a property writes the upgrade too.
    let mut doc2 = self::doc(false, &[("count", PropValue::Int(4))]);
    let tx = cmd::set_prop(&doc2, BlockId(1), "votes", PropValue::Int(5)).unwrap();
    apply(&mut doc2, tx);
    assert_eq!(doc2.get(BlockId(1)).unwrap().props.get("votes"), Some(&PropValue::Int(5)));
    assert_eq!(stored_version(&doc2.get(BlockId(1)).unwrap().props), 2);
}

#[test]
fn a_newer_block_and_a_failing_migration_read_as_stored() {
    let newer = doc(false, &[("count", PropValue::Int(3)), (VERSION_KEY, PropValue::Int(3))]);
    assert_eq!(newer.block_ref(BlockId(1)).unwrap().prop("votes"), Some(&PropValue::Int(0)));
    assert!(newer.upgrade_ops(BlockId(1)).is_empty());
    let failing = doc(true, &[("count", PropValue::Int(3))]);
    assert_eq!(failing.block_ref(BlockId(1)).unwrap().prop("votes"), Some(&PropValue::Int(0)));
    assert!(failing.upgrade_ops(BlockId(1)).is_empty());
    for odd in [PropValue::Int(0), PropValue::Int(-2), PropValue::Text("2".into())] {
        let props = Props::from([(VERSION_KEY.to_owned(), odd)]);
        assert_eq!(stored_version(&props), 1);
    }
}

#[test]
fn a_type_without_a_migration_reads_as_stored() {
    let mut registry = Registry::new();
    let mut schema = BlockSchema::new("acme.plain", ContentKind::Inline, ChildPolicy::None);
    schema.version = 2;
    registry.register(schema).unwrap();
    let mut doc = Document::new(Arc::new(registry));
    let block = BlockDraft::new(BlockId(1), "acme.plain").prop("x", PropValue::Int(1));
    doc.import(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
    assert!(doc.migrated(BlockId(1)).is_none());
    assert!(doc.upgrade_ops(BlockId(1)).is_empty());
}

#[test]
fn setting_a_property_compares_with_what_the_block_reads() {
    // It reads as 3 votes; setting 0, the default, is a change.
    let mut doc = doc(false, &[("count", PropValue::Int(3))]);
    let tx = cmd::set_prop(&doc, BlockId(1), "votes", PropValue::Int(0)).expect("a change");
    apply(&mut doc, tx);
    let block = doc.get(BlockId(1)).unwrap();
    assert_eq!(block.props.get("votes"), Some(&PropValue::Int(0)));
    assert_eq!(stored_version(&block.props), 2);
}

#[test]
fn blocks_made_or_retyped_here_record_their_version() {
    let specs = Specs::with(vec![Box::new(Poll { panics: false })]).unwrap();
    let mut doc = Document::new(specs.registry());
    let para = BlockDraft::new(BlockId(1), kinds::PARAGRAPH).text(InlineText::plain("x"));
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block: para }).unwrap();
    // Turned into a poll.
    let one = Selection::Blocks(vec![BlockId(1)]);
    let tx = cmd::convert_block(&doc, &one, "acme.poll", &Props::new()).expect("a change");
    apply(&mut doc, tx);
    assert_eq!(stored_version(&doc.get(BlockId(1)).unwrap().props), 2);
    assert!(doc.migrated(BlockId(1)).is_none());
    // Turned back into a paragraph, it drops the poll's version.
    let tx = cmd::convert_block(&doc, &one, kinds::PARAGRAPH, &Props::new()).expect("a change");
    apply(&mut doc, tx);
    assert!(!doc.get(BlockId(1)).unwrap().props.contains_key(VERSION_KEY));
    // Inserted new after a block.
    let mut ids = SeqIds::new(50);
    let caret = Selection::caret(BlockId(1), 1);
    let tx =
        cmd::insert_block(&doc, &caret, "acme.poll", &Props::new(), &mut ids).expect("inserted");
    apply(&mut doc, tx);
    let poll =
        doc.flat().into_iter().find(|id| doc.get(*id).unwrap().kind.is("acme.poll")).unwrap();
    assert_eq!(stored_version(&doc.get(poll).unwrap().props), 2);
}

#[test]
fn a_block_from_a_newer_version_is_not_edited_here() {
    let mut doc = doc(false, &[("votes", PropValue::Int(3)), (VERSION_KEY, PropValue::Int(3))]);
    let id = BlockId(1);
    let refused = [
        Op::SetProp { id, key: "votes".into(), value: Some(PropValue::Int(4)) },
        Op::SetProp { id, key: "votes".into(), value: None },
        Op::SetTune { id, key: "background".into(), value: Some(PropValue::Text("red".into())) },
        Op::SetKind { id, kind: BlockKind::new(kinds::PARAGRAPH) },
    ];
    for op in refused {
        assert_eq!(doc.apply(&op), Err(ModelError::Newer(id)), "{op:?}");
    }
    assert!(cmd::set_tune(&doc, &Selection::Blocks(vec![id]), "background", None).is_none());
    // It still moves and goes.
    let para = BlockDraft::new(BlockId(2), kinds::PARAGRAPH);
    doc.apply(&Op::InsertBlock { parent: None, index: 1, block: para }).unwrap();
    assert_eq!(doc.apply(&Op::MoveBlock { id, parent: None, index: 1 }), Ok(()));
    assert_eq!(doc.apply(&Op::RemoveBlock { id }), Ok(()));
}

/// A newer poll with text, then a paragraph with text.
fn newer_and_paragraph() -> Document {
    let mut doc = doc(false, &[(VERSION_KEY, PropValue::Int(3))]);
    let text = Op::ReplaceText { id: BlockId(1), range: 0..0, with: InlineText::plain("poll") };
    doc.import(&text).unwrap();
    let para = BlockDraft::new(BlockId(2), kinds::PARAGRAPH).text(InlineText::plain("para"));
    doc.apply(&Op::InsertBlock { parent: None, index: 1, block: para }).unwrap();
    doc
}

#[test]
fn the_text_and_marks_of_a_newer_block_are_not_edited_here() {
    let mut doc = newer_and_paragraph();
    let id = BlockId(1);
    let refused = [
        Op::ReplaceText { id, range: 0..1, with: InlineText::plain("P") },
        Op::AddMark { id, range: 0..4, mark: Mark::Bold },
        Op::RemoveMark { id, range: 0..4, kind: MarkKind::Bold },
    ];
    for op in refused {
        assert_eq!(doc.apply(&op), Err(ModelError::Newer(id)), "{op:?}");
    }
    assert_eq!(doc.get(id).unwrap().content.text(), "poll", "nothing changed");
    assert!(doc.is_newer(id));
    assert!(!doc.is_newer(BlockId(2)));
    assert!(!doc.is_newer(BlockId(99)), "a block that is not there");
}

#[test]
fn a_selection_wide_mark_or_tune_skips_a_newer_block() {
    let mut doc = newer_and_paragraph();
    let (poll, para) = (BlockId(1), BlockId(2));
    let bold = |doc: &Document, id| {
        let Some(Content::Inline(inline)) = &doc.get(id).map(|block| &block.content) else {
            panic!("text")
        };
        inline.range_has(0..4, MarkKind::Bold)
    };
    let text = Selection::Text { anchor: Position::new(poll, 0), head: Position::new(para, 4) };
    let tx = cmd::toggle_mark(&doc, &text, MarkKind::Bold, None).expect("the paragraph takes it");
    apply(&mut doc, tx);
    assert!(bold(&doc, para) && !bold(&doc, poll));
    assert!(cmd::selection_has(&doc, &text, MarkKind::Bold), "all the text it may edit has it");
    let tx = cmd::toggle_mark(&doc, &text, MarkKind::Bold, None).expect("and loses it");
    apply(&mut doc, tx);
    assert!(!bold(&doc, para));
    let tx = cmd::set_color(&doc, &text, Some("red")).expect("a color too");
    apply(&mut doc, tx);
    let tx = cmd::toggle_highlight(&doc, &text, "yellow").expect("and a highlight");
    apply(&mut doc, tx);

    let blocks = Selection::Blocks(vec![poll, para]);
    let red = Some(PropValue::Text("red".into()));
    let tx = cmd::set_tune(&doc, &blocks, "background", red.clone()).expect("the paragraph");
    apply(&mut doc, tx);
    assert_eq!(doc.get(para).unwrap().tunes.get("background"), red.as_ref());
    assert_eq!(doc.get(poll).unwrap().tunes.get("background"), None);
    // Only the newer block: nothing to do.
    assert!(cmd::toggle_mark(&doc, &Selection::range(poll, 0, 4), MarkKind::Bold, None).is_none());
    assert!(cmd::set_tune(&doc, &Selection::Blocks(vec![poll]), "background", red).is_none());
}
