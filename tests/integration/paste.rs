// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use editor_commands as cmd;
use editor_model::{BlockDraft, IdSource as _, Intent, Limits, Op, Selection, Transaction, kinds};
use editor_qa::{Session, assert_valid};

fn nested(session: &mut Session, depth: usize) -> Vec<editor_model::BlockId> {
    let mut chain = vec![session.doc().root()[0]];
    for _ in 1..depth {
        let id = session.store.ids().next_id();
        let block =
            BlockDraft::new(id, kinds::PARAGRAPH).text(editor_model::InlineText::plain("child"));
        let tx = Transaction::new(Intent::Command).op(Op::InsertBlock {
            parent: chain.last().copied(),
            index: 0,
            block,
        });
        session.store.apply(&tx, None).unwrap();
        chain.push(id);
    }
    chain
}

/// Copying a block selection that names a block and its child copies
/// the block once, with the child under it.
#[test]
fn copying_a_parent_and_its_child() {
    let mut session = Session::new(1);
    session.type_text("parent");
    let chain = nested(&mut session, 2);
    let doc = session.doc();
    let fragment = cmd::copy_fragment(&doc, &Selection::Blocks(chain.clone()));
    let fragment = fragment.expect("copy of a parent and its child gave nothing");
    assert_eq!(fragment.root().len(), 1, "the parent is copied once");
    assert_eq!(fragment.len(), 2, "the child is copied once");
    assert_eq!(fragment.children(Some(fragment.root()[0])).len(), 1, "the child is under it");
    let tx = cmd::duplicate_blocks(&doc, &Selection::Blocks(chain), session.store.ids());
    assert!(tx.is_some(), "duplicate of a parent and its child did nothing");
}

/// A nested fragment pasted near the depth limit goes in, its deepest
/// blocks lifted to fit, rather than the whole paste being dropped.
#[test]
fn pasting_nested_blocks_near_the_depth_limit() {
    let mut session = Session::new(1);
    let chain = nested(&mut session, 4);
    let doc = session.doc();
    let fragment = cmd::copy_fragment(&doc, &Selection::Blocks(vec![chain[0]])).unwrap();
    let mut deep = Session::new(2);
    let limit = Limits::default().depth;
    let spot = nested(&mut deep, limit - 1);
    let doc = deep.doc();
    let at = Selection::caret(*spot.last().unwrap(), 0);
    let tx = cmd::insert_fragment(&doc, &at, &fragment, deep.store.ids());
    assert!(tx.is_some(), "the paste was dropped whole");
    deep.selection = at;
    let before = doc.len();
    assert!(deep.run(tx), "the store refused the paste");
    let doc = deep.doc();
    assert_valid(&doc, "pasted deep");
    assert_eq!(doc.len(), before + 4, "every pasted block went in");
    let deepest = doc.flat().into_iter().map(|id| doc.depth(id)).max();
    assert_eq!(deepest, Some(limit), "the deepest blocks were lifted to the limit");
}

/// Blocks pasted at the depth limit itself, each nested under the one
/// before, all go in at that level and keep their order.
#[test]
fn pasting_nested_blocks_at_the_depth_limit() {
    let mut session = Session::new(1);
    session.type_text("top");
    let chain = nested(&mut session, 3);
    let doc = session.doc();
    let fragment = cmd::copy_fragment(&doc, &Selection::Blocks(vec![chain[0]])).unwrap();
    let mut deep = Session::new(2);
    let limit = Limits::default().depth;
    let spot = *nested(&mut deep, limit).last().unwrap();
    let doc = deep.doc();
    let at = Selection::caret(spot, doc.get(spot).unwrap().content.len());
    let tx = cmd::insert_fragment(&doc, &at, &fragment, deep.store.ids());
    deep.selection = at;
    assert!(deep.run(tx), "the paste was dropped");
    let doc = deep.doc();
    assert_valid(&doc, "pasted at the limit");
    let siblings = doc.children(doc.parent(spot)).to_vec();
    let texts: Vec<&str> =
        siblings.iter().filter_map(|id| doc.get(*id)).map(|b| b.content.text()).collect();
    assert_eq!(texts, ["child", "top", "child", "child"], "lifted after the copy, in order");
    assert!(siblings.iter().all(|id| doc.children(Some(*id)).is_empty()));
}

/// Pasting several blocks into a code block keeps the code block and
/// puts the rest after it; the document stays valid.
#[test]
fn pasting_blocks_into_code() {
    let mut session = Session::new(1);
    session.type_text("one");
    let doc = session.doc();
    let tx = cmd::split_block(&doc, &session.selection, session.store.ids());
    session.run(tx);
    session.type_text("two");
    let doc = session.doc();
    let fragment = cmd::copy_fragment(&doc, &Selection::Blocks(doc.root().to_vec())).unwrap();
    let tx = cmd::convert_block(&doc, &session.selection, kinds::CODE, &Default::default());
    session.run(tx);
    let doc = session.doc();
    let tx = cmd::insert_fragment(&doc, &session.selection, &fragment, session.store.ids());
    session.run(tx);
    assert_valid(&session.doc(), "pasted into code");
}
