// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Commands that meet a table: turning a selection into another type
//! leaves a table in it as it is, and Backspace or Delete next to a
//! table selects it rather than removing it.

use std::sync::Arc;

use editor_commands::{Unit, convert_block, delete_backward, delete_forward};
use editor_model::*;

const TABLE: BlockId = BlockId(10);
const A: BlockId = BlockId(1);
const B: BlockId = BlockId(2);

fn doc() -> Document {
    let mut registry = Registry::new();
    for kind in [kinds::PARAGRAPH, kinds::HEADING] {
        registry.register(BlockSchema::new(kind, ContentKind::Inline, ChildPolicy::Any)).unwrap();
    }
    registry.register(BlockSchema::new("table", ContentKind::Table, ChildPolicy::None)).unwrap();
    let mut doc = Document::new(Arc::new(registry));
    let column = Column::new(ColumnId(2));
    let table = TableDraft::new(vec![RowId(1)], vec![column]);
    let blocks = [
        BlockDraft::new(A, kinds::PARAGRAPH).text(InlineText::plain("before")),
        BlockDraft::new(TABLE, "table").table(table),
        BlockDraft::new(B, kinds::PARAGRAPH).text(InlineText::plain("after")),
    ];
    for (index, block) in blocks.into_iter().enumerate() {
        doc.apply(&Op::InsertBlock { parent: None, index, block }).unwrap();
    }
    doc
}

fn apply(doc: &mut Document, tx: &Transaction) {
    for op in &tx.ops {
        doc.apply(op).unwrap();
    }
}

#[test]
fn turning_a_selection_into_headings_leaves_the_table_as_it_is() {
    let mut doc = doc();
    let all = Selection::Blocks(vec![A, TABLE, B]);
    let tx = convert_block(&doc, &all, kinds::HEADING, &Props::new()).expect("the paragraphs turn");
    apply(&mut doc, &tx);
    assert!(doc.get(A).unwrap().kind.is(kinds::HEADING));
    assert!(doc.get(B).unwrap().kind.is(kinds::HEADING));
    assert!(doc.get(TABLE).unwrap().kind.is("table"));
}

#[test]
fn backspace_and_delete_next_to_a_table_select_it() {
    let doc = doc();
    let tx = delete_backward(&doc, &Selection::caret(B, 0), Unit::Grapheme).expect("a selection");
    assert!(tx.ops.is_empty(), "nothing is removed");
    assert_eq!(tx.selection, Some(Selection::Blocks(vec![TABLE])));
    let tx = delete_forward(&doc, &Selection::caret(A, 6), Unit::Grapheme).expect("a selection");
    assert!(tx.ops.is_empty(), "nothing is removed");
    assert_eq!(tx.selection, Some(Selection::Blocks(vec![TABLE])));
    assert!(doc.contains(TABLE));
}
