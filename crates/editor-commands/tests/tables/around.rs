// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Commands that meet a table: turning a selection into another type
//! leaves a table in it as it is, and Backspace or Delete next to a
//! table selects it rather than removing it. A text selection over a
//! table ends past it, and cells between two cells form a rectangle.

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

#[test]
fn a_text_selection_over_a_table_ends_past_it() {
    let doc = doc();
    let from_before = Position::new(A, 3);
    let over = editor_commands::text_over_table(&doc, from_before, TABLE);
    let head = Position::new(B, 0);
    assert_eq!(over, Some(Selection::Text { anchor: from_before, head }), "down to the next text");
    let from_after = Position::new(B, 2);
    let over = editor_commands::text_over_table(&doc, from_after, TABLE);
    let head = Position::new(A, 6);
    assert_eq!(over, Some(Selection::Text { anchor: from_after, head }), "up to the end above");
}

#[test]
fn a_text_selection_over_a_table_with_no_text_past_it_selects_blocks() {
    let mut doc = doc();
    doc.apply(&Op::RemoveBlock { id: B }).unwrap();
    let over = editor_commands::text_over_table(&doc, Position::new(A, 1), TABLE);
    assert_eq!(over, Some(Selection::Blocks(vec![A, TABLE])));
    let order = doc.flat();
    let between = editor_commands::blocks_between(&doc, &order, TABLE, A);
    assert_eq!(between, Some(Selection::Blocks(vec![A, TABLE])), "either way round");
    assert_eq!(editor_commands::blocks_between(&doc, &order, TABLE, B), None, "B is gone");
}

#[test]
fn cells_between_two_cells_list_the_anchor_first_and_the_head_last() {
    let mut doc = doc();
    let column = Column::new(ColumnId(3));
    doc.apply(&Op::InsertColumn { table: TABLE, index: 1, column }).unwrap();
    doc.apply(&Op::InsertRow { table: TABLE, index: 1, row: RowId(4) }).unwrap();
    let (a, b) = (CellKey::new(RowId(4), ColumnId(3)), CellKey::new(RowId(1), ColumnId(2)));
    let cells = editor_commands::cells_between(&doc, TABLE, a, b);
    let want = Selection::Cells {
        table: TABLE,
        rows: vec![RowId(4), RowId(1)],
        columns: vec![ColumnId(3), ColumnId(2)],
    };
    assert_eq!(cells, Some(want));
    let gone = CellKey::new(RowId(9), ColumnId(2));
    assert_eq!(editor_commands::cells_between(&doc, TABLE, a, gone), None);
    assert_eq!(editor_commands::cells_between(&doc, A, a, b), None, "not a table");
}
