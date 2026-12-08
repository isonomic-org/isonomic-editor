// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use editor_commands as cmd;
use editor_model::{Limits, Props, Selection, kinds};
use editor_qa::{Session, assert_valid, fingerprint, flat_paragraphs, sync};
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
#[ignore = "BUG-16"]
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

/// A remote keystroke in a block the receiver left out for the block
/// limit re-reads the whole document each time.
#[test]
#[ignore = "BUG-07"]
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

/// Undo of Enter re-reads the whole document rather than the blocks it
/// touched.
#[test]
#[ignore = "BUG-06"]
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
