// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Many edits in one long block, and commands on many blocks at once,
//! give the same result as one edit or one block at a time, and the
//! replica holds what the snapshot shows. The time they take is in the
//! `scale` example.

use editor_commands as cmd;
use editor_model::{
    BlockDraft, BlockId, IdSource as _, InlineText, Intent, Mark, MarkKind, Op, Selection,
    Transaction, kinds,
};
use editor_qa::{Session, assert_valid, fingerprint, reopened, sync};

fn long_block(session: &mut Session, text: &str) -> BlockId {
    let id = session.doc().root()[0];
    let tx = Transaction::new(Intent::Command).op(Op::ReplaceText {
        id,
        range: 0..0,
        with: InlineText::plain(text),
    });
    session.store.apply(&tx, None).expect("text");
    id
}

fn text_of(session: &Session, id: BlockId) -> String {
    session.doc().get(id).unwrap().content.text().to_owned()
}

#[test]
fn replace_all_in_a_long_block_is_a_few_edits_and_exact() {
    let mut session = Session::new(1);
    let original = "ab cd ".repeat(4_000);
    let id = long_block(&mut session, &original);
    // Some bold text, which the text between matches keeps.
    let bold = Transaction::new(Intent::Command).op(Op::AddMark {
        id,
        range: 600..900,
        mark: Mark::new(MarkKind::Bold, None),
    });
    session.store.apply(&bold, None).expect("bold");
    let before = fingerprint(&session.doc());
    let doc = session.doc();
    let found = cmd::find_text(&doc, "cd");
    assert_eq!(found.len(), 4_000);
    let tx = cmd::replace_matches(&doc, &found, "XYZ").expect("replace");
    // One edit per match, so text between matches is never put back.
    assert_eq!(tx.ops.len(), 4_000);
    assert!(session.run(Some(tx)));
    assert_eq!(text_of(&session, id), original.replace("cd", "XYZ"));
    let doc = session.doc();
    let inline = match &doc.get(id).unwrap().content {
        editor_model::Content::Inline(inline) => inline.clone(),
        other => panic!("{other:?}"),
    };
    // "ab " at 600 is still bold, and so is the replacement that took
    // the marks of the bold "cd" it replaced.
    let shifted = 600 + 100;
    assert!(inline.range_has(shifted..shifted + 3, MarkKind::Bold));
    assert!(inline.range_has(shifted + 3..shifted + 6, MarkKind::Bold));
    assert!(!inline.range_has(0..3, MarkKind::Bold));
    assert_valid(&doc, "replaced");
    assert_eq!(fingerprint(&reopened(&session.store, 2)), fingerprint(&doc));
    assert!(session.undo());
    assert_eq!(fingerprint(&session.doc()), before);
}

#[test]
fn far_apart_matches_keep_an_edit_each() {
    let mut session = Session::new(1);
    let gap = " ".repeat(5_000);
    let original = format!("one{gap}one{gap}one");
    let id = long_block(&mut session, &original);
    let doc = session.doc();
    let found = cmd::find_text(&doc, "one");
    let tx = cmd::replace_matches(&doc, &found, "two").expect("replace");
    assert_eq!(tx.ops.len(), 3);
    assert!(session.run(Some(tx)));
    assert_eq!(text_of(&session, id), original.replace("one", "two"));
    assert_eq!(session.selection, Selection::caret(id, original.len()));
}

#[test]
fn replace_all_keeps_concurrent_edits_and_anchors_between_matches() {
    let mut a = Session::new(1);
    let id = long_block(&mut a, "X bcd X");
    let mut b = a.join(2);
    let anchor = a.store.anchor(editor_model::Position::new(id, 4)).expect("anchor");
    // While one replica replaces both X, the other edits the text
    // between them.
    let doc = a.doc();
    let found = cmd::find_text(&doc, "X");
    assert!(a.run(cmd::replace_matches(&doc, &found, "YY")));
    let edit = Transaction::new(Intent::Command)
        .op(Op::ReplaceText { id, range: 3..4, with: InlineText::new() })
        .op(Op::AddMark { id, range: 2..3, mark: Mark::new(MarkKind::Bold, None) });
    b.store.apply(&edit, None).expect("edit");
    sync(&mut a, &mut b);
    assert_eq!(fingerprint(&a.doc()), fingerprint(&b.doc()));
    assert_eq!(text_of(&a, id), "YY bd YY");
    let doc = a.doc();
    let editor_model::Content::Inline(inline) = &doc.get(id).unwrap().content else {
        panic!("not rich text")
    };
    assert!(inline.range_has(3..4, MarkKind::Bold));
    // The anchor on "d" stays on it.
    assert_eq!(a.store.resolve(&anchor).map(|at| at.offset), Some(4));
}

#[test]
fn many_marks_in_one_transaction_match_the_replica() {
    let mut session = Session::new(1);
    let original = "word ".repeat(12_000);
    let id = long_block(&mut session, &original);
    let before = fingerprint(&session.doc());
    let mut tx = Transaction::new(Intent::Command);
    for (at, start) in (0..original.len() - 10).step_by(25).enumerate() {
        let op = match at % 4 {
            0 => Op::AddMark { id, range: start..start + 4, mark: Mark::new(MarkKind::Bold, None) },
            1 => Op::AddMark {
                id,
                range: start + 2..start + 9,
                mark: Mark::new(MarkKind::Link, Some(&format!("https://example.com/{at}"))),
            },
            2 => Op::AddMark {
                id,
                range: start..start + 12,
                mark: Mark::new(MarkKind::Italic, None),
            },
            _ => Op::RemoveMark { id, range: start + 1..start + 3, kind: MarkKind::Italic },
        };
        tx.ops.push(op);
    }
    // Text put in next to marked text takes exactly the marks given.
    tx.ops.push(Op::ReplaceText { id, range: 4..4, with: InlineText::plain("plain") });
    session.store.apply(&tx, None).expect("marks");
    let doc = session.doc();
    assert_valid(&doc, "marked");
    assert_eq!(fingerprint(&reopened(&session.store, 2)), fingerprint(&doc));
    let editor_model::Content::Inline(inline) = &doc.get(id).unwrap().content else {
        panic!("not rich text")
    };
    assert!(inline.range_has(0..4, MarkKind::Bold));
    assert!(!inline.range_has(4..9, MarkKind::Bold));
    assert!(session.undo());
    assert_eq!(fingerprint(&session.doc()), before);
}

/// A document of `count` callouts, each with two paragraphs inside.
fn nested(session: &mut Session, count: usize) -> Vec<BlockId> {
    let mut tx = Transaction::new(Intent::Command);
    let mut tops = Vec::new();
    for index in 0..count {
        let top = session.store.ids().next_id();
        let draft =
            BlockDraft::new(top, kinds::CALLOUT).text(InlineText::plain(&format!("{index}")));
        tx.ops.push(Op::InsertBlock { parent: None, index, block: draft });
        for child in 0..2 {
            let id = session.store.ids().next_id();
            let draft = BlockDraft::new(id, kinds::PARAGRAPH).text(InlineText::plain("in"));
            tx.ops.push(Op::InsertBlock { parent: Some(top), index: child, block: draft });
        }
        tops.push(top);
    }
    session.store.apply_unrecorded(&tx).expect("build");
    tops
}

/// The blocks a delete of `selected` removes, first to last.
fn removed(session: &Session, selected: Vec<BlockId>) -> Vec<BlockId> {
    let tx = cmd::delete_selection(&session.doc(), &Selection::Blocks(selected)).expect("delete");
    let mut ids: Vec<BlockId> = tx
        .ops
        .iter()
        .map(|op| match op {
            Op::RemoveBlock { id } => *id,
            other => panic!("{other:?}"),
        })
        .collect();
    ids.reverse();
    ids
}

#[test]
fn a_block_selection_acts_on_each_outermost_block_once_in_order() {
    for count in [5, 400] {
        let mut session = Session::new(1);
        let tops = nested(&mut session, count);
        let doc = session.doc();
        // Every other callout, given back to front, twice over, with the
        // children of all of them and an ID that is no block.
        let chosen: Vec<BlockId> = tops.iter().copied().step_by(2).collect();
        let mut selected: Vec<BlockId> = chosen.iter().rev().copied().collect();
        selected.extend(chosen.iter().copied());
        for top in &tops {
            selected.extend(doc.children(Some(*top)));
        }
        selected.push(BlockId(u128::MAX));
        // The children of an unselected callout are acted on instead.
        let mut expected = Vec::new();
        for (at, top) in tops.iter().enumerate() {
            match at % 2 {
                0 => expected.push(*top),
                _ => expected.extend(doc.children(Some(*top))),
            }
        }
        assert_eq!(removed(&session, selected), expected, "{count} callouts");
    }
}

#[test]
fn every_block_selected_converts_indents_deletes_and_undoes() {
    let mut session = Session::new(1);
    let tops = nested(&mut session, 600);
    let before = fingerprint(&session.doc());
    let all = Selection::Blocks(session.doc().flat());
    let props = editor_model::Props::new();
    let doc = session.doc();
    assert!(session.run(cmd::convert_block(&doc, &all, kinds::QUOTE, &props)));
    let doc = session.doc();
    assert!(tops.iter().all(|id| doc.get(*id).unwrap().kind.is(kinds::QUOTE)));
    assert!(session.run(cmd::indent(&doc, &Selection::Blocks(tops[1..].to_vec()))));
    let doc = session.doc();
    assert_eq!(
        doc.root().len(),
        2,
        "every quote but the first went under it, then the last paragraph"
    );
    assert_eq!(doc.children(Some(tops[0])).len(), 2 + tops.len() - 1);
    assert_valid(&doc, "indented");
    let all = Selection::Blocks(doc.flat());
    assert!(session.run(cmd::delete_selection(&doc, &all)));
    assert_valid(&session.doc(), "deleted");
    assert!(session.doc().len() < 3);
    while session.undo() {}
    assert_eq!(fingerprint(&session.doc()), before);
}
