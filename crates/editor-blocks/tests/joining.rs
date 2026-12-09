// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Typed or pasted text that joins with the text after it into one
//! grapheme leaves a caret where editing goes on; pasted text puts it
//! past that grapheme.

mod common;

use std::sync::Arc;

use common::Session;
use editor_blocks::standard_registry;
use editor_commands as cmd;
use editor_formats::from_plain_text;
use editor_model::*;

const TEXTS: [&str; 5] = ["\u{1f469}", "e", "\u{1f1f7}", "a\u{1f469}b", "字"];
const INSERTS: [&str; 5] = ["\u{200d}", "\u{1f468}\u{200d}", "\u{301}", "\u{1f1eb}", "x\u{200d}"];

fn at(text: &str, offset: usize) -> Session {
    let mut s = Session::new(1);
    s.type_text(text);
    s.selection = Selection::caret(s.block(0), offset);
    s
}

fn boundaries(text: &str) -> impl Iterator<Item = usize> + '_ {
    (0..=text.len()).filter(|at| is_grapheme_boundary(text, *at))
}

/// The caret can be anchored, at the start of its grapheme when typed
/// text left it inside one (an anchor is only taken on a boundary).
fn caret_is_usable(s: &Session) -> bool {
    s.selection.head().is_some_and(|mut head| {
        let doc = s.doc();
        let Some(block) = doc.get(head.block) else { return false };
        let text = block.content.text();
        if !is_grapheme_boundary(text, head.offset) {
            head.offset = prev_grapheme(text, head.offset);
        }
        s.store.anchor(head).is_some()
    })
}

#[test]
fn typing_text_that_joins_leaves_a_caret_enter_can_split_at() {
    for text in TEXTS {
        for with in INSERTS {
            for offset in boundaries(text) {
                let mut s = at(text, offset);
                let doc = s.doc();
                assert!(s.run(cmd::insert_text(&doc, &s.selection, with, None)));
                assert!(caret_is_usable(&s), "{text:?}@{offset} {with:?}");
                assert!(s.enter(), "{text:?}@{offset} {with:?}");
                assert_eq!(format!("{}{}", s.text(0), s.text(1)), {
                    let mut out = text.to_owned();
                    out.insert_str(offset, with);
                    out
                });
            }
        }
    }
}

#[test]
fn pasting_text_that_joins_leaves_a_usable_caret() {
    for text in TEXTS {
        for with in INSERTS {
            for offset in boundaries(text) {
                for pasted in [with.to_owned(), format!("p\n{with}"), format!("{with}\n{with}")] {
                    let mut s = at(text, offset);
                    let fragment = from_plain_text(
                        &pasted,
                        Arc::new(standard_registry()),
                        &mut SeqIds::new(500),
                    );
                    let doc = s.doc();
                    let tx = cmd::insert_fragment(&doc, &s.selection, &fragment, s.store.ids());
                    assert!(s.run(tx), "{pasted:?} into {text:?}@{offset}");
                    assert!(caret_is_usable(&s), "{pasted:?} into {text:?}@{offset}");
                }
            }
        }
    }
}
