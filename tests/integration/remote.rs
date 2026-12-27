// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use editor_commands as cmd;
use editor_model::{Limits, Props, Selection, kinds};
use editor_qa::{Session, assert_valid, fingerprint, flat_paragraphs, sync, sync_all};
use editor_store::Store;

/// One replica turns a paragraph into a heading while another nests a
/// block under it; both lift the nested block out and agree.
#[test]
fn concurrent_child_policy_repairs_agree() {
    let mut a = Session::new(1);
    a.type_text("parent");
    let doc = a.doc();
    let tx = cmd::split_block(&doc, &a.selection, a.store.ids());
    a.run(tx);
    a.type_text("child");
    let mut b = a.join(2);
    let parent = a.doc().root()[0];
    let child = a.doc().root()[1];
    let doc = a.doc();
    a.run(cmd::convert_block(&doc, &Selection::caret(parent, 0), kinds::HEADING, &Props::new()));
    let doc = b.doc();
    b.run(cmd::indent(&doc, &Selection::caret(child, 0)));
    assert_eq!(b.doc().parent(child), Some(parent));
    sync(&mut a, &mut b);
    assert_eq!(fingerprint(&a.doc()), fingerprint(&b.doc()));
    assert_valid(&a.doc(), "after repairs");
    assert_eq!(a.doc().parent(child), None);
}

/// Both replicas turn the last block into a divider at once; each adds
/// a paragraph to type in, and after sync the document has one, not two.
#[test]
fn concurrent_trailing_repairs_add_one_paragraph() {
    let mut a = Session::new(1);
    a.type_text("x");
    let mut b = a.join(2);
    let last = a.doc().root()[0];
    let doc = a.doc();
    a.run(cmd::convert_block(&doc, &Selection::caret(last, 0), kinds::DIVIDER, &Props::new()));
    let doc = b.doc();
    b.run(cmd::convert_block(&doc, &Selection::caret(last, 0), kinds::DIVIDER, &Props::new()));
    sync(&mut a, &mut b);
    assert_eq!(fingerprint(&a.doc()), fingerprint(&b.doc()));
    assert_eq!(a.doc().len(), 2, "{} blocks after both repaired", a.doc().len());
}

/// Three replicas each turn the last block into a divider at once;
/// after they sync, one paragraph follows it on every one.
#[test]
fn three_concurrent_trailing_repairs_add_one_paragraph() {
    let mut a = Session::new(1);
    a.type_text("x");
    let mut b = a.join(2);
    let mut c = a.join(3);
    let last = a.doc().root()[0];
    for session in [&mut a, &mut b, &mut c] {
        let doc = session.doc();
        let tx =
            cmd::convert_block(&doc, &Selection::caret(last, 0), kinds::DIVIDER, &Props::new());
        session.run(tx);
    }
    let mut all = [a, b, c];
    sync_all(&mut all);
    let [a, b, c] = &all;
    assert_eq!(fingerprint(&a.doc()), fingerprint(&b.doc()));
    assert_eq!(fingerprint(&a.doc()), fingerprint(&c.doc()));
    assert_eq!(a.doc().len(), 2, "{} blocks after three repairs", a.doc().len());
}

/// Text typed into either replica's repair paragraph before they sync
/// is kept, whichever paragraph has the lower ID.
#[test]
fn text_typed_into_a_repair_paragraph_is_kept() {
    for typist in [0, 1] {
        let mut a = Session::new(1);
        a.type_text("x");
        let mut b = a.join(2);
        let last = a.doc().root()[0];
        for session in [&mut a, &mut b] {
            let doc = session.doc();
            let tx =
                cmd::convert_block(&doc, &Selection::caret(last, 0), kinds::DIVIDER, &Props::new());
            session.run(tx);
        }
        let writer = if typist == 0 { &mut a } else { &mut b };
        let filler = writer.doc().root()[1];
        writer.selection = Selection::caret(filler, 0);
        writer.type_text("hi");
        sync(&mut a, &mut b);
        assert_eq!(fingerprint(&a.doc()), fingerprint(&b.doc()));
        let doc = a.doc();
        assert!(doc.get(filler).is_some_and(|block| block.content.text() == "hi"));
        assert_valid(&doc, "after sync");
    }
}

/// Empty paragraphs a person adds after the repair's are not repairs:
/// another replica keeps them.
#[test]
fn empty_paragraphs_a_person_adds_at_the_end_stay() {
    let mut a = Session::new(1);
    a.type_text("x");
    let last = a.doc().root()[0];
    let doc = a.doc();
    a.run(cmd::convert_block(&doc, &Selection::caret(last, 0), kinds::DIVIDER, &Props::new()));
    let mut b = a.join(2);
    let filler = b.doc().root()[1];
    b.selection = Selection::caret(filler, 0);
    for _ in 0..2 {
        let doc = b.doc();
        let tx = cmd::split_block(&doc, &b.selection, b.store.ids());
        b.run(tx);
    }
    assert_eq!(b.doc().len(), 4);
    sync(&mut a, &mut b);
    assert_eq!(fingerprint(&a.doc()), fingerprint(&b.doc()));
    assert_eq!(a.doc().len(), 4, "{} blocks", a.doc().len());
}

/// A remote keystroke in a block the receiver left out for the block
/// limit changes nothing here and reads no more than that block.
#[test]
fn remote_edits_past_the_block_limit_do_not_re_read_everything() {
    let mut big = Session::with_limits(1, Limits { blocks: 200, ..Limits::default() });
    let tx = flat_paragraphs(&mut big.store, 150);
    big.store.apply_unrecorded(&tx).unwrap();
    let bytes = big.store.export_snapshot().unwrap();
    let mut small =
        Store::with_limits(editor_qa::registry(), 2, Limits { blocks: 100, ..Limits::default() });
    small.import(&bytes).unwrap();
    let last = *big.doc().root().last().unwrap();
    big.selection = Selection::caret(last, 0);
    let reads = small.full_reads();
    for _ in 0..10 {
        big.type_text("k");
        let update = big.store.export_since(&small.version()).unwrap();
        small.import(&update).unwrap();
    }
    assert!(
        small.full_reads() - reads <= 1,
        "{} full reads for 10 keys",
        small.full_reads() - reads
    );
}

/// Undo of Enter reads only the blocks it touched, not the whole
/// document.
#[test]
fn undo_of_enter_does_not_re_read_everything() {
    let mut a = Session::new(1);
    let tx = flat_paragraphs(&mut a.store, 200);
    a.store.apply_unrecorded(&tx).unwrap();
    a.selection = Selection::caret(a.doc().root()[100], 3);
    let doc = a.doc();
    let tx = cmd::split_block(&doc, &a.selection, a.store.ids());
    a.run(tx);
    let reads = a.store.full_reads();
    a.undo();
    assert_eq!(a.store.full_reads(), reads, "undo of Enter read every block again");
}
