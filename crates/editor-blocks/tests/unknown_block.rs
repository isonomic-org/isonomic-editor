// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A block of a type the registry does not know: kept whole, never
//! typed into, converted or searched, and moved, copied, duplicated
//! and deleted as a block.

mod common;

use std::sync::Arc;

use common::Session;
use editor_blocks::standard_registry;
use editor_commands as cmd;
use editor_formats::{from_json, from_markdown, to_json_string, to_markdown};
use editor_model::*;

const BEFORE: BlockId = BlockId(1);
const POLL: BlockId = BlockId(2);
const INSIDE: BlockId = BlockId(3);
const AFTER: BlockId = BlockId(4);

fn registry() -> Arc<Registry> {
    Arc::new(standard_registry())
}

/// `before`, an `acme.poll` with marked text and an atom holding the
/// paragraph `inside`, then `after`.
fn doc() -> Document {
    let mut doc = Document::new(registry());
    let mut text = InlineText::styled("Lunch?", Marks { bold: true, ..Marks::default() });
    text.append(&InlineText::plain(" where\nsecond line "));
    let atom = Atom { kind: "mention".into(), attrs: Props::new() };
    text.append(&InlineText::atom(atom, Marks::default()));
    let blocks = [
        (None, BlockDraft::new(BEFORE, kinds::PARAGRAPH).text(InlineText::plain("before"))),
        (None, BlockDraft::new(POLL, "acme.poll").text(text).prop("options", "a b")),
        (Some(POLL), BlockDraft::new(INSIDE, kinds::PARAGRAPH).text(InlineText::plain("inside"))),
        (None, BlockDraft::new(AFTER, kinds::PARAGRAPH).text(InlineText::plain("after"))),
    ];
    for (parent, block) in blocks {
        let index = doc.children(parent).len();
        doc.apply(&Op::InsertBlock { parent, index, block }).unwrap();
    }
    doc
}

fn poll(doc: &Document) -> &Block {
    doc.get(POLL).unwrap()
}

/// Applies a transaction to a copy of `doc`.
fn applied(doc: &Document, tx: &Transaction) -> Document {
    let mut out = doc.clone();
    for op in &tx.ops {
        out.apply(op).unwrap();
    }
    out
}

#[test]
fn an_unknown_block_keeps_its_text_but_the_editor_does_not_edit_it() {
    let doc = doc();
    assert!(!doc.registry().is_known(&poll(&doc).kind));
    assert!(poll(&doc).content.has_text(), "its text is stored");
    assert_eq!(doc.registry().content(&poll(&doc).kind), ContentKind::Inline);
    assert!(!doc.edits_text(POLL) && !doc.registry().edits_text(poll(&doc)));
    assert_eq!(doc.editable(POLL), Some(&Content::None));
    assert!(doc.edits_text(BEFORE) && doc.edits_text(INSIDE));
    assert_eq!(doc.editable(BlockId(99)), None);
}

#[test]
fn every_text_command_refuses_inside_an_unknown_block() {
    let doc = doc();
    let mut ids = SeqIds::new(50);
    let caret = Selection::caret(POLL, 0);
    let range = Selection::range(POLL, 0, 5);
    for selection in [&caret, &range, &Selection::caret(POLL, 6)] {
        assert!(cmd::insert_text(&doc, selection, "x", None).is_none());
        assert!(cmd::delete_backward(&doc, selection, cmd::Unit::Grapheme).is_none());
        assert!(cmd::delete_forward(&doc, selection, cmd::Unit::Word).is_none());
        assert!(cmd::split_block(&doc, selection, &mut ids).is_none());
        assert!(cmd::toggle_mark(&doc, selection, MarkKind::Italic, None).is_none());
        assert!(cmd::set_link(&doc, selection, Some("https://example.com")).is_none());
        assert!(cmd::set_color(&doc, selection, Some("red")).is_none());
        assert!(cmd::toggle_highlight(&doc, selection, "yellow").is_none());
        assert!(cmd::paste_as_written(&doc, selection, "pasted").is_none());
        assert!(cmd::input_rule(&doc, selection, &mut ids).is_none());
        assert!(cmd::menu_trigger(&doc, selection).is_none());
        assert!(cmd::select_all(&doc, selection).is_none());
        let fragment = from_markdown("pasted", registry(), &mut SeqIds::new(80));
        assert!(cmd::insert_fragment(&doc, selection, &fragment, &mut ids).is_none());
    }
    assert!(!cmd::pastes_as_written(&doc, &caret));
    assert!(cmd::selection_ranges(&doc, &range).is_empty());
}

#[test]
fn an_unknown_block_is_not_converted() {
    let doc = doc();
    let just = Selection::Blocks(vec![POLL]);
    assert!(cmd::convert_block(&doc, &just, kinds::HEADING, &Props::new()).is_none());
    // Among other blocks, only the others change.
    let both = Selection::Blocks(vec![BEFORE, POLL]);
    let tx = cmd::convert_block(&doc, &both, kinds::QUOTE, &Props::new()).unwrap();
    let after = applied(&doc, &tx);
    assert!(after.get(BEFORE).unwrap().kind.is(kinds::QUOTE));
    assert_eq!(poll(&after), poll(&doc));
}

#[test]
fn find_and_replace_never_match_an_unknown_block() {
    let doc = doc();
    assert!(cmd::find_text(&doc, "lunch").is_empty());
    let found = cmd::find_text(&doc, "i");
    assert!(found.iter().all(|(id, _)| *id != POLL), "{found:?}");
    assert!(found.iter().any(|(id, _)| *id == INSIDE), "its children are searched");
    // A match that names it anyway is left out.
    let forged = [(POLL, 0..5)];
    assert!(cmd::replaceable_matches(&doc, &forged).is_empty());
    assert!(cmd::replace_matches(&doc, &forged, "Dinner").is_none());
}

#[test]
fn backspace_and_delete_next_to_an_unknown_block_keep_what_is_nested_in_it() {
    // Delete at the end of `before` removes the block after it, but
    // what is nested in it moves out first.
    let doc = doc();
    let at_end = Selection::caret(BEFORE, "before".len());
    let tx = cmd::delete_forward(&doc, &at_end, cmd::Unit::Grapheme).unwrap();
    let after = applied(&doc, &tx);
    assert!(!after.contains(POLL));
    assert_eq!(after.get(INSIDE).unwrap().content.text(), "inside");
    assert_eq!(after.get(BEFORE).unwrap().content.text(), "before", "no text joined");
}

#[test]
fn a_text_selection_across_an_unknown_block_takes_it_whole() {
    let doc = doc();
    let across =
        Selection::Text { anchor: Position::new(BEFORE, 3), head: Position::new(AFTER, 2) };
    let copied = cmd::copy_fragment(&doc, &across).unwrap();
    assert_eq!(copied.get(POLL), Some(poll(&doc)), "copied whole, text, marks and atom");
    // Marks and links do not reach into it.
    let tx = cmd::toggle_mark(&doc, &across, MarkKind::Italic, None).unwrap();
    assert_eq!(poll(&applied(&doc, &tx)).content, poll(&doc).content);
    // Deleting the range removes it with the rest.
    let tx = cmd::delete_selection(&doc, &across).unwrap();
    let after = applied(&doc, &tx);
    assert!(!after.contains(POLL) && !after.contains(INSIDE));
    assert_eq!(after.get(BEFORE).unwrap().content.text(), "befter");
}

#[test]
fn an_unknown_block_moves_copies_duplicates_and_deletes_as_a_block() {
    let doc = doc();
    let just = Selection::Blocks(vec![POLL]);
    let up = applied(&doc, &cmd::move_up(&doc, &just).unwrap());
    assert_eq!(up.root(), &[POLL, BEFORE, AFTER]);
    assert_eq!(up.get(POLL), poll(&doc).into());

    let copied = cmd::copy_fragment(&doc, &just).unwrap();
    assert_eq!(copied.get(POLL), Some(poll(&doc)));
    assert_eq!(copied.children(Some(POLL)), &[INSIDE]);

    let mut ids = SeqIds::new(100);
    let tx = cmd::duplicate_blocks(&doc, &just, &mut ids).unwrap();
    let twice = applied(&doc, &tx);
    let Some(Selection::Blocks(copies)) = &tx.selection else { panic!("blocks selected") };
    let copy = twice.get(copies[0]).unwrap();
    assert_eq!(
        (&copy.kind, &copy.props, &copy.content),
        (&poll(&doc).kind, &poll(&doc).props, &poll(&doc).content)
    );
    assert_eq!(twice.children(Some(copies[0])).len(), 1);

    let gone = applied(&doc, &cmd::delete_selection(&doc, &just).unwrap());
    assert!(!gone.contains(POLL));
}

#[test]
fn a_pasted_unknown_block_goes_in_as_a_block() {
    let doc = doc();
    let just = Selection::Blocks(vec![POLL]);
    let mut fragment = cmd::copy_fragment(&doc, &just).unwrap();
    fragment.apply(&Op::RemoveBlock { id: INSIDE }).unwrap();
    let at = Selection::caret(AFTER, 2);
    let mut ids = SeqIds::new(200);
    let tx = cmd::insert_fragment(&doc, &at, &fragment, &mut ids).unwrap();
    let after = applied(&doc, &tx);
    assert_eq!(after.get(AFTER).unwrap().content.text(), "after", "not pasted as text");
    let pasted = after.root().iter().find(|id| ![BEFORE, POLL, AFTER].contains(id)).unwrap();
    assert_eq!(after.get(*pasted).unwrap().content, poll(&doc).content);
    // The caret stays out of it.
    assert!(
        tx.selection.as_ref().and_then(Selection::head).is_none_or(|head| head.block != *pasted)
    );
}

#[test]
fn an_unknown_block_round_trips_every_format() {
    let doc = doc();
    let json = to_json_string(&doc);
    let back = from_json(&json, registry(), Limits::default()).unwrap();
    assert_eq!(poll(&back), poll(&doc));
    assert_eq!(to_json_string(&back), json);
    let markdown = to_markdown(&doc);
    assert!(markdown.contains("```isonomic:acme.poll\n"), "{markdown}");
    let again = from_markdown(&markdown, registry(), &mut SeqIds::new(300));
    assert_eq!(poll(&again), poll(&doc));
    assert_eq!(again.children(Some(POLL)), &[INSIDE]);
}

#[test]
fn normalization_leaves_an_unknown_block_alone_and_puts_text_after_it() {
    let mut s = Session::new(1);
    let first = s.block(0);
    let block = BlockDraft::new(BlockId(7), "acme.poll").text(InlineText::plain("q"));
    let tx =
        Transaction::new(Intent::Command).op(Op::InsertBlock { parent: None, index: 1, block });
    assert!(s.run(Some(tx)));
    let doc = s.doc();
    // The unknown block is kept as it is, and a paragraph follows it,
    // so there is somewhere to type after it.
    assert_eq!(doc.root().len(), 3);
    assert_eq!(doc.root()[..2], [first, BlockId(7)]);
    assert_eq!(doc.get(BlockId(7)).unwrap().content.text(), "q");
    assert!(doc.edits_text(doc.root()[2]));
    // It takes any child, and nothing is lifted out of it.
    let child = BlockDraft::new(BlockId(8), kinds::DIVIDER);
    let tx = Transaction::new(Intent::Command).op(Op::InsertBlock {
        parent: Some(BlockId(7)),
        index: 0,
        block: child,
    });
    assert!(s.run(Some(tx)));
    assert_eq!(s.doc().parent(BlockId(8)), Some(BlockId(7)));
    // A transaction that leaves the document as it is repairs nothing.
    let doc = s.doc();
    let none = cmd::normalize(&doc, &Changes::default(), &mut SeqIds::new(900));
    assert!(none.is_empty());
}
