// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text pasted into a code block as written stays within the limits:
//! past the paste limit nothing is pasted, and an edit that would take
//! the block past its text limit is refused.

use std::sync::Arc;

use editor_blocks::standard_registry;
use editor_commands as cmd;
use editor_model::*;

fn code_block(limits: Limits) -> (Document, Selection) {
    let mut doc = Document::with_limits(Arc::new(standard_registry()), limits);
    let block = BlockDraft::new(BlockId(1), kinds::CODE).text(InlineText::plain("a"));
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
    (doc, Selection::caret(BlockId(1), 1))
}

/// Applies the transaction's operations in order; false when one is refused.
fn apply(doc: &mut Document, tx: &Transaction) -> bool {
    tx.ops.iter().all(|op| doc.apply(op).is_ok())
}

#[test]
fn a_paste_past_the_paste_limit_is_refused() {
    let (doc, caret) = code_block(Limits { text_bytes: 4, paste_bytes: 8, ..Limits::default() });
    assert!(cmd::pastes_as_written(&doc, &caret));
    assert!(cmd::paste_as_written(&doc, &caret, "123456789").is_none());
}

#[test]
fn a_paste_past_the_text_limit_changes_nothing() {
    let (mut doc, caret) =
        code_block(Limits { text_bytes: 4, paste_bytes: 8, ..Limits::default() });
    let before = doc.get(BlockId(1)).unwrap().content.text().to_string();
    if let Some(tx) = cmd::paste_as_written(&doc, &caret, "b\nc\nd") {
        let mut copy = doc.clone();
        assert!(!apply(&mut copy, &tx), "the block would hold 6 bytes");
    }
    // A paste that fits goes in as written.
    let tx = cmd::paste_as_written(&doc, &caret, "b\nc").expect("fits");
    assert!(apply(&mut doc, &tx));
    assert_ne!(doc.get(BlockId(1)).unwrap().content.text(), before);
    assert_eq!(doc.get(BlockId(1)).unwrap().content.text(), "ab\nc");
}
