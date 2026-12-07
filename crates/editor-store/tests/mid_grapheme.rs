// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Offsets are on grapheme boundaries: a range with an end inside one
//! is refused, and leaves the document as it was.

use std::sync::Arc;

use editor_model::*;
use editor_store::Store;

fn tx(op: Op) -> Transaction {
    Transaction { ops: vec![op], selection: None, intent: Intent::Command }
}

fn store_with(text: &str) -> (Store, BlockId) {
    let mut registry = Registry::new();
    registry.register(BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any));
    let mut store = Store::new(Arc::new(registry), 1);
    let id = store.ids().next_id();
    let block = BlockDraft::new(id, kinds::PARAGRAPH).text(InlineText::plain(text));
    store.apply(&tx(Op::InsertBlock { parent: None, index: 0, block }), None).unwrap();
    (store, id)
}

#[test]
fn offsets_inside_a_grapheme_are_refused() {
    // Offset 1 is between a letter and its combining accent; offset 4
    // is between a person and the joiner after it in an emoji sequence;
    // offset 4 again is between two regional indicators of one flag.
    for (text, at) in [("e\u{301}", 1), ("👩‍👩‍👧", 4), ("🇫🇷", 4), ("a\r\nb", 2)] {
        assert!(!is_grapheme_boundary(text, at), "{text:?} at {at}");
        let ops = |id| {
            [
                Op::ReplaceText { id, range: at..at, with: InlineText::plain("x") },
                Op::ReplaceText { id, range: 0..at, with: InlineText::new() },
                Op::ReplaceText { id, range: at..text.len(), with: InlineText::new() },
                Op::AddMark { id, range: 0..at, mark: Mark::Bold },
                Op::RemoveMark { id, range: at..text.len(), kind: MarkKind::Bold },
            ]
        };
        let (mut store, id) = store_with(text);
        for op in ops(id) {
            let shown = format!("{op:?}");
            assert!(store.apply(&tx(op), None).is_err(), "accepted: {shown}");
            let doc = store.snapshot();
            assert_eq!(doc.get(id).unwrap().content.to_inline(), InlineText::plain(text));
        }
        assert!(store.anchor(Position::new(id, at)).is_none());
        // Whole graphemes are fine.
        assert!(store.anchor(Position::new(id, text.len())).is_some());
        let whole = Op::AddMark { id, range: 0..text.len(), mark: Mark::Bold };
        assert!(store.apply(&tx(whole), None).is_ok());
    }
}

#[test]
fn grapheme_floor_moves_back_to_a_boundary() {
    let text = "ae\u{301}👩‍👧z";
    assert_eq!(grapheme_floor(text, 0), 0);
    assert_eq!(grapheme_floor(text, 1), 1);
    assert_eq!(grapheme_floor(text, 2), 1, "between the letter and its accent");
    assert_eq!(grapheme_floor(text, 3), 1, "inside the accent itself");
    let emoji = 1 + "e\u{301}".len();
    for inside in emoji + 1..emoji + "👩‍👧".len() {
        assert_eq!(grapheme_floor(text, inside), emoji);
    }
    assert_eq!(grapheme_floor(text, text.len()), text.len());
    assert_eq!(grapheme_floor(text, text.len() + 5), text.len(), "past the end, the end");
    assert_eq!(grapheme_floor("", 3), 0);
}
