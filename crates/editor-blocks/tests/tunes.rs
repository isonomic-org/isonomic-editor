// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tunes: settings any block carries, such as its background. Setting
//! one is a command; it survives the canonical form and leaves text and
//! type alone.

use std::sync::Arc;

use editor_blocks::{BACKGROUND_TUNE, BACKGROUNDS, standard_registry};
use editor_commands as cmd;
use editor_formats::{from_json, to_json_string};
use editor_model::*;

fn doc_of(kinds: &[&str]) -> Document {
    let mut doc = Document::new(Arc::new(standard_registry()));
    for (index, kind) in kinds.iter().enumerate() {
        let id = BlockId(index as u128 + 1);
        let block = BlockDraft::new(id, *kind).text(InlineText::plain("text"));
        doc.apply(&Op::InsertBlock { parent: None, index, block }).unwrap();
    }
    doc
}

fn apply(doc: &mut Document, tx: Transaction) {
    for op in &tx.ops {
        doc.apply(op).unwrap();
    }
}

fn background(doc: &Document, id: u128) -> Option<&str> {
    doc.get(BlockId(id))?.tunes.get(BACKGROUND_TUNE)?.as_text()
}

#[test]
fn a_background_is_set_on_every_selected_block_and_cleared() {
    let mut doc = doc_of(&[kinds::PARAGRAPH, kinds::HEADING, kinds::DIVIDER]);
    let all = Selection::Blocks(vec![BlockId(1), BlockId(2), BlockId(3)]);
    let blue = Some(PropValue::Text(BACKGROUNDS[3].into()));
    let tx = cmd::set_tune(&doc, &all, BACKGROUND_TUNE, blue.clone()).expect("a change");
    assert_eq!(tx.ops.len(), 3);
    assert_eq!(tx.selection, Some(all.clone()), "the selection stays");
    apply(&mut doc, tx);
    for id in 1..=3 {
        assert_eq!(background(&doc, id), Some("blue"));
    }
    assert!(cmd::set_tune(&doc, &all, BACKGROUND_TUNE, blue).is_none(), "nothing to change");
    // Only the blocks that differ change.
    let one = Selection::Blocks(vec![BlockId(2)]);
    let tx = cmd::set_tune(&doc, &one, BACKGROUND_TUNE, None).unwrap();
    apply(&mut doc, tx);
    let tx = cmd::set_tune(&doc, &all, BACKGROUND_TUNE, None).unwrap();
    assert_eq!(tx.ops.len(), 2);
    apply(&mut doc, tx);
    assert!((1..=3).all(|id| background(&doc, id).is_none()));
    assert!(doc.get(BlockId(1)).unwrap().content.text() == "text");
}

#[test]
fn a_caret_sets_the_tune_of_its_block_and_json_keeps_it() {
    let mut doc = doc_of(&[kinds::PARAGRAPH, kinds::QUOTE]);
    let caret = Selection::caret(BlockId(2), 1);
    let red = Some(PropValue::Text("red".into()));
    let tx = cmd::set_tune(&doc, &caret, BACKGROUND_TUNE, red).unwrap();
    apply(&mut doc, tx);
    assert_eq!(background(&doc, 1), None);
    assert_eq!(background(&doc, 2), Some("red"));
    let back = from_json(&to_json_string(&doc), Arc::new(standard_registry()), Limits::default());
    assert_eq!(background(&back.unwrap(), 2), Some("red"));
}
