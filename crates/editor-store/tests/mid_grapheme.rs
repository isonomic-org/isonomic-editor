// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text ranges and anchors whose ends fall inside a grapheme cluster
//! are invalid positions and are refused.

mod common;

use common::*;
use editor_model::*;
use editor_store::Store;

#[test]
#[ignore = "issue #48"]
fn offsets_inside_a_grapheme_are_refused() {
    // Offset 1 is between a letter and its combining accent; offset 4
    // is between a person and the joiner after it in an emoji sequence.
    for (text, at) in [("e\u{301}", 1), ("👩‍👩‍👧", 4)] {
        assert!(!InlineText::plain(text).is_boundary(at));
        let mut store = Store::new(registry(), 1);
        let id = add(&mut store, None, 0, text);
        let ops = [
            replace(id, at..at, "x"),
            replace(id, 0..at, ""),
            Op::AddMark { id, range: 0..at, mark: Mark::Bold },
            Op::RemoveMark { id, range: at..text.len(), kind: MarkKind::Bold },
        ];
        for op in ops {
            let shown = format!("{op:?}");
            assert!(store.apply(&tx(vec![op]), None).is_err(), "accepted: {shown}");
            assert_eq!(
                store.snapshot().get(id).unwrap().content.to_inline(),
                InlineText::plain(text)
            );
        }
        assert!(store.anchor(Position::new(id, at)).is_none());
    }
}
