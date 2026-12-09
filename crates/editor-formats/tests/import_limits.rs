// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Markdown and plain text read under the caller's limits: the import
//! size, the text, block and depth limits, and the blocks that were cut.

use std::sync::Arc;

use editor_formats::*;
use editor_model::{BlockId, Limits, Registry, SeqIds};

fn markdown(text: &str, limits: Limits) -> Result<Imported, FormatError> {
    from_markdown_with_limits(text, Arc::new(Registry::new()), &mut SeqIds::new(1), limits)
}

fn plain(text: &str, limits: Limits) -> Result<Imported, FormatError> {
    from_plain_text_with_limits(text, Arc::new(Registry::new()), &mut SeqIds::new(1), limits)
}

fn text(read: &Imported, id: BlockId) -> &str {
    read.doc.get(id).unwrap().content.text()
}

#[test]
fn input_past_the_import_limit_is_refused() {
    let limits = Limits { paste_bytes: 4, ..Limits::default() };
    assert_eq!(markdown("hello", limits.clone()).unwrap_err(), FormatError::TooLarge);
    assert_eq!(plain("hello", limits.clone()).unwrap_err(), FormatError::TooLarge);
    assert!(markdown("hell", limits.clone()).is_ok());
    assert!(plain("hell", limits).is_ok());
}

#[test]
fn the_document_is_held_to_the_limits_it_was_read_under() {
    let limits = Limits { blocks: 2, ..Limits::default() };
    let read = markdown("one\n\ntwo\n\nthree", limits.clone()).unwrap();
    assert_eq!(read.doc.len(), 2);
    assert_eq!(read.doc.limits(), &limits);
    assert_eq!(plain("one\ntwo\nthree", limits).unwrap().doc.len(), 2);
}

#[test]
fn nesting_past_the_depth_limit_is_not_read_as_nested() {
    let limits = Limits { depth: 1, ..Limits::default() };
    let read = markdown("- a\n  - b\n", limits).unwrap();
    // The nested item goes in at the deepest level allowed.
    assert_eq!(read.doc.len(), 2);
    assert_eq!(read.doc.root().len(), 2);
}

#[test]
fn the_blocks_cut_to_the_text_limit_are_named() {
    let limits = Limits { text_bytes: 3, ..Limits::default() };
    let read = markdown("abcdef\n\nab\n\n- wxyz", limits.clone()).unwrap();
    let root = read.doc.root();
    assert_eq!(read.cut, [root[0], root[2]]);
    assert_eq!(text(&read, root[0]), "abc");
    assert_eq!(text(&read, root[2]), "wxy");
    let read = plain("ab\nabcd", limits).unwrap();
    assert_eq!(read.cut, [read.doc.root()[1]]);
    assert_eq!(text(&read, read.cut[0]), "abc");
}

#[test]
fn a_block_that_was_cut_and_then_left_out_is_not_named() {
    let limits = Limits { text_bytes: 3, blocks: 1, ..Limits::default() };
    let read = plain("ab\nabcd", limits).unwrap();
    assert!(read.cut.is_empty());
}

#[test]
fn the_functions_without_limits_read_as_before() {
    let registry = Arc::new(Registry::new());
    let doc = from_markdown("a\n\nb", registry.clone(), &mut SeqIds::new(1));
    assert_eq!(doc.len(), 2);
    assert_eq!(doc.limits(), &Limits::default());
    let doc = from_plain_text("a\nb", registry, &mut SeqIds::new(1));
    assert_eq!(doc.len(), 2);
}
