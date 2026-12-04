// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dropping dragged blocks, and holding a paste to the block types a
//! compact editor offers.

mod common;

use std::sync::Arc;

use common::Session;
use editor_blocks::standard_registry;
use editor_commands::{self as cmd, DropPlace};
use editor_formats::{from_markdown, to_markdown};
use editor_model::*;

fn read(markdown: &str) -> Document {
    from_markdown(markdown, Arc::new(standard_registry()), &mut SeqIds::new(1))
}

/// The document after a transaction, or `None` when there was none.
fn after(doc: &Document, tx: Option<Transaction>) -> Option<String> {
    let mut doc = doc.clone();
    for op in &tx?.ops {
        doc.apply(op).unwrap();
    }
    Some(to_markdown(&doc))
}

#[test]
fn a_block_drops_before_after_and_into_another() {
    let doc = read("- one\n- two\n- three\n");
    let [one, two, three] = doc.root()[..] else { panic!("three items") };
    let blocks = |ids: &[BlockId]| Selection::Blocks(ids.to_vec());

    let tx = cmd::move_blocks(&doc, &blocks(&[three]), DropPlace::Before(one));
    assert_eq!(after(&doc, tx.clone()).unwrap(), "- three\n- one\n- two\n");
    assert_eq!(tx.unwrap().selection, Some(blocks(&[three])), "it comes out selected");
    let tx = cmd::move_blocks(&doc, &blocks(&[one]), DropPlace::After(three));
    assert_eq!(after(&doc, tx).unwrap(), "- two\n- three\n- one\n");
    let tx = cmd::move_blocks(&doc, &blocks(&[three]), DropPlace::Into(one));
    assert_eq!(after(&doc, tx).unwrap(), "- one\n  - three\n- two\n");
    // Several blocks go together, in their order, as one transaction.
    let tx = cmd::move_blocks(&doc, &blocks(&[two, one]), DropPlace::After(three));
    assert_eq!(after(&doc, tx).unwrap(), "- three\n- one\n- two\n");
    // From inside a block out to the top.
    let nested = read("- one\n  - inner\n- two\n");
    let inner = nested.children(Some(nested.root()[0]))[0];
    let tx = cmd::move_blocks(&nested, &blocks(&[inner]), DropPlace::After(nested.root()[1]));
    assert_eq!(after(&nested, tx).unwrap(), "- one\n- two\n- inner\n");
}

#[test]
fn a_drop_that_changes_nothing_or_cannot_be_made_is_none() {
    let doc = read("- one\n  - inner\n- two\n\n---\n");
    let [one, two, divider] = doc.root()[..] else { panic!("three blocks") };
    let inner = doc.children(Some(one))[0];
    let blocks = |ids: &[BlockId]| Selection::Blocks(ids.to_vec());
    // Where it already is.
    assert!(cmd::move_blocks(&doc, &blocks(&[one]), DropPlace::Before(two)).is_none());
    assert!(cmd::move_blocks(&doc, &blocks(&[two]), DropPlace::After(one)).is_none());
    // Into or beside itself or what it holds.
    assert!(!cmd::can_drop(&doc, &blocks(&[one]), DropPlace::Into(one)));
    assert!(!cmd::can_drop(&doc, &blocks(&[one]), DropPlace::After(inner)));
    // Into a block that takes no children.
    assert!(!cmd::can_drop(&doc, &blocks(&[two]), DropPlace::Into(divider)));
    assert!(cmd::can_drop(&doc, &blocks(&[two]), DropPlace::After(divider)));
    // Nothing selected, or a block that is gone.
    assert!(!cmd::can_drop(&doc, &blocks(&[]), DropPlace::After(two)));
    let gone = BlockId(0xdead);
    assert!(!cmd::can_drop(&doc, &blocks(&[gone]), DropPlace::After(two)));
    assert!(!cmd::can_drop(&doc, &blocks(&[two]), DropPlace::After(gone)));
}

#[test]
fn a_drop_is_one_undo_step() {
    let mut s = Session::new(1);
    s.type_text("one");
    s.enter();
    s.type_text("two");
    let (one, two) = (s.block(0), s.block(1));
    let doc = s.doc();
    assert!(s.run(cmd::move_blocks(&doc, &Selection::Blocks(vec![two]), DropPlace::Before(one))));
    assert_eq!(s.markdown(), "two\n\none\n");
    assert!(s.undo());
    assert_eq!(s.markdown(), "one\n\ntwo\n");
}

#[test]
fn a_restricted_paste_keeps_text_and_leaves_out_what_has_none() {
    let fragment = read("# Title\n\n> quoted\n\n---\n\n- item\n  - nested\n\nplain\n");
    let offers = |kind: &str| [kinds::PARAGRAPH, kinds::BULLETED].contains(&kind);
    let restricted = cmd::restrict_fragment(&fragment, &offers);
    let kinds_of = |list: &[editor_model::BlockKind]| -> Vec<String> {
        list.iter().map(|kind| kind.as_str().to_owned()).collect()
    };
    assert_eq!(kinds_of(&restricted.left_out), [kinds::DIVIDER], "the divider is reported");
    assert_eq!(kinds_of(&restricted.changed), [kinds::HEADING, kinds::QUOTE]);
    assert!(!restricted.is_whole());
    let held = restricted.fragment;
    assert_eq!(to_markdown(&held), "Title\n\nquoted\n\n- item\n  - nested\n\nplain\n");
    for id in held.flat() {
        let block = held.get(id).unwrap();
        assert!(offers(block.kind.as_str()), "{}", block.kind.as_str());
        assert!(fragment.contains(id), "IDs are kept for paste to replace");
    }
    // A heading's level goes with its type.
    let title = held.root()[0];
    assert!(held.get(title).unwrap().props.is_empty());
    // Offering everything changes nothing.
    let all = cmd::restrict_fragment(&fragment, &|_| true);
    assert!(all.is_whole());
    assert_eq!(to_markdown(&all.fragment), to_markdown(&fragment));
}

#[test]
fn a_left_out_block_gives_its_place_to_its_children() {
    // A callout holding a child, then a table of contents: neither is
    // offered, and only the callout has text.
    let mut fragment = Document::new(Arc::new(standard_registry()));
    let draft = |n: u128, kind: &str, text: &str| {
        BlockDraft::new(BlockId(n), kind).text(InlineText::plain(text))
    };
    for (parent, index, block) in [
        (None, 0, draft(1, kinds::CALLOUT, "Note")),
        (Some(BlockId(1)), 0, draft(2, kinds::BULLETED, "under it")),
        (None, 1, draft(3, kinds::TABLE_OF_CONTENTS, "")),
        (None, 2, draft(4, kinds::PARAGRAPH, "after")),
    ] {
        fragment.apply(&Op::InsertBlock { parent, index, block }).unwrap();
    }
    let offers = |kind: &str| [kinds::PARAGRAPH, kinds::BULLETED].contains(&kind);
    let restricted = cmd::restrict_fragment(&fragment, &offers);
    assert_eq!(restricted.left_out.len(), 1, "the table of contents is reported");
    assert_eq!(restricted.changed.len(), 1, "the callout is reported");
    let held = restricted.fragment;
    let shape: Vec<(String, usize)> = held
        .flat()
        .iter()
        .map(|id| (held.get(*id).unwrap().content.text().to_owned(), held.depth(*id)))
        .collect();
    let want = [("Note", 1), ("under it", 2), ("after", 1)];
    let want: Vec<(String, usize)> = want.iter().map(|(t, d)| ((*t).to_owned(), *d)).collect();
    assert_eq!(shape, want, "{}", to_markdown(&held));
}
