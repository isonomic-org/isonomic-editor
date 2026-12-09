// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text commands over a cell: typing, deleting, marks, select-all,
//! Escape and copy with the caret or a range in a cell, and with cells
//! selected.

use editor_commands::*;
use editor_model::*;

use crate::support::TABLE;
use crate::support::*;

#[test]
fn typing_in_a_cell_edits_its_text_and_moves_the_caret() {
    let doc = doc();
    let tx = insert_text(&doc, &caret(key(0, 1), 1), "x", None).expect("typed");
    assert_eq!(tx.intent, Intent::Typing);
    assert!(matches!(tx.ops[..], [Op::ReplaceCellText { .. }]));
    let doc = after(&doc, &tx);
    assert_eq!(text(&doc, key(0, 1)), "0x.1");
    assert_eq!(tx.selection, Some(caret(key(0, 1), 2)));
    assert_eq!(doc.get(BEFORE).unwrap().content.text(), "before", "no block text changes");
}

#[test]
fn typing_over_a_range_in_a_cell_replaces_it() {
    let doc = doc();
    let range = Selection::cell_range(TABLE, key(1, 1), 3, 0);
    let tx = insert_text(&doc, &range, "ab", None).expect("typed");
    let doc = after(&doc, &tx);
    assert_eq!(text(&doc, key(1, 1)), "ab");
    assert_eq!(tx.selection, Some(caret(key(1, 1), 2)));
}

#[test]
fn typing_in_an_empty_cell_fills_it() {
    let doc = doc_of(TableDraft::new(vec![row(0)], vec![Column::new(col(0))]));
    let tx = insert_text(&doc, &caret(key(0, 0), 0), "new", None).expect("typed");
    let doc = after(&doc, &tx);
    assert_eq!(text(&doc, key(0, 0)), "new");
    assert_eq!(doc.filled_cells(), 1);
}

#[test]
fn typing_takes_the_marks_before_the_caret() {
    let mut doc = doc();
    let bold = Op::AddCellMark { table: TABLE, cell: key(0, 0), range: 0..3, mark: Mark::Bold };
    doc.apply(&bold).unwrap();
    let doc = after(&doc, &insert_text(&doc, &caret(key(0, 0), 3), "!", None).unwrap());
    assert!(table(&doc).cell(key(0, 0)).unwrap().range_has(0..4, MarkKind::Bold));
}

#[test]
fn typing_with_cells_selected_replaces_the_anchor_cell() {
    let doc = doc();
    let tx = insert_text(&doc, &cells(&[1, 2], &[2, 0]), "z", None).expect("typed");
    let doc = after(&doc, &tx);
    assert_eq!(text(&doc, key(1, 2)), "z", "the anchor cell, first row and first column listed");
    assert_eq!(text(&doc, key(2, 0)), "2.0", "the others keep their text");
    assert_eq!(tx.selection, Some(caret(key(1, 2), 1)));
}

#[test]
fn backspace_and_delete_inside_a_cell() {
    let doc = doc();
    let tx = delete_backward(&doc, &caret(key(0, 0), 2), Unit::Grapheme).expect("deleted");
    assert_eq!(text(&after(&doc, &tx), key(0, 0)), "00");
    assert_eq!(tx.selection, Some(caret(key(0, 0), 1)));
    let tx = delete_forward(&doc, &caret(key(0, 0), 0), Unit::Grapheme).expect("deleted");
    assert_eq!(text(&after(&doc, &tx), key(0, 0)), ".0");
    assert_eq!(tx.selection, Some(caret(key(0, 0), 0)));
}

#[test]
fn deleting_a_word_in_a_cell() {
    let mut doc = doc();
    let words = Op::ReplaceCellText {
        table: TABLE,
        cell: key(0, 0),
        range: 0..3,
        with: InlineText::plain("one two"),
    };
    doc.apply(&words).unwrap();
    let tx = delete_backward(&doc, &caret(key(0, 0), 7), Unit::Word).expect("deleted");
    assert_eq!(text(&after(&doc, &tx), key(0, 0)), "one ");
}

#[test]
fn backspace_at_the_start_and_delete_at_the_end_of_a_cell_do_nothing() {
    let doc = doc();
    assert_eq!(delete_backward(&doc, &caret(key(1, 1), 0), Unit::Grapheme), None);
    assert_eq!(delete_forward(&doc, &caret(key(1, 1), 3), Unit::Word), None);
    let empty = doc_of(TableDraft::new(vec![row(0), row(1)], vec![Column::new(col(0))]));
    assert_eq!(delete_backward(&empty, &caret(key(1, 0), 0), Unit::Grapheme), None);
}

#[test]
fn deleting_a_range_in_a_cell() {
    let doc = doc();
    let range = Selection::cell_range(TABLE, key(2, 2), 0, 2);
    let tx = delete_backward(&doc, &range, Unit::Grapheme).expect("deleted");
    assert_eq!(tx.intent, Intent::Delete);
    assert_eq!(text(&after(&doc, &tx), key(2, 2)), "2");
    assert_eq!(tx.selection, Some(caret(key(2, 2), 0)));
}

#[test]
fn deleting_with_cells_selected_clears_them_and_keeps_rows_and_columns() {
    let doc = doc();
    let selection = cells(&[0, 1], &[0, 1]);
    let tx = delete_selection(&doc, &selection).expect("cleared");
    assert_eq!(tx.ops.len(), 4, "one clear per filled cell, one transaction");
    let cleared = after(&doc, &tx);
    for cell in [key(0, 0), key(0, 1), key(1, 0), key(1, 1)] {
        assert_eq!(text(&cleared, cell), "");
    }
    assert_eq!(text(&cleared, key(2, 2)), "2.2");
    assert_eq!(table(&cleared).rows().len(), 3);
    assert_eq!(tx.selection, Some(selection.clone()), "the cells stay selected");
    assert_eq!(delete_backward(&cleared, &selection, Unit::Grapheme), None, "nothing to clear");
}

#[test]
fn a_cell_selection_that_does_not_fit_is_refused() {
    let doc = doc();
    let gone = CellKey::new(RowId(1), col(0));
    assert_eq!(insert_text(&doc, &caret(gone, 0), "x", None), None);
    assert_eq!(insert_text(&doc, &caret(key(0, 0), 9), "x", None), None, "past the text");
    let other = Selection::cell_caret(BEFORE, key(0, 0), 0);
    assert_eq!(insert_text(&doc, &other, "x", None), None, "not a table");
    let mut accents = doc.clone();
    let op = Op::ReplaceCellText {
        table: TABLE,
        cell: key(0, 0),
        range: 0..3,
        with: InlineText::plain("é"),
    };
    accents.apply(&op).unwrap();
    assert_eq!(insert_text(&accents, &caret(key(0, 0), 1), "x", None), None, "not a boundary");
}

#[test]
fn an_end_inside_a_grapheme_goes_back_to_its_start() {
    let mut doc = doc();
    let with = InlineText::plain("e\u{301}👍🏽");
    doc.apply(&Op::ReplaceCellText { table: TABLE, cell: key(0, 0), range: 0..3, with }).unwrap();
    // 7 is between the thumb and its skin tone.
    let tx = delete_backward(&doc, &caret(key(0, 0), 7), Unit::Grapheme).expect("deleted");
    assert_eq!(text(&after(&doc, &tx), key(0, 0)), "👍🏽", "the accented letter before it");
    assert_eq!(tx.selection, Some(caret(key(0, 0), 0)));
    // 1 is between the letter and its accent.
    let tx = insert_text(&doc, &caret(key(0, 0), 1), "x", None).expect("typed");
    assert_eq!(text(&after(&doc, &tx), key(0, 0)), "xe\u{301}👍🏽");
    assert_eq!(tx.selection, Some(caret(key(0, 0), 1)));
    let tx = delete_forward(&doc, &caret(key(0, 0), 1), Unit::Grapheme).expect("deleted");
    assert_eq!(text(&after(&doc, &tx), key(0, 0)), "👍🏽");
}

#[test]
fn a_mark_toggles_over_a_range_in_a_cell() {
    let doc = doc();
    let range = Selection::cell_range(TABLE, key(0, 2), 0, 3);
    assert!(!selection_has(&doc, &range, MarkKind::Italic));
    let tx = toggle_mark(&doc, &range, MarkKind::Italic, None).expect("marked");
    assert!(matches!(tx.ops[..], [Op::AddCellMark { .. }]));
    let marked = after(&doc, &tx);
    assert!(selection_has(&marked, &range, MarkKind::Italic));
    let tx = toggle_mark(&marked, &range, MarkKind::Italic, None).expect("unmarked");
    assert!(matches!(tx.ops[..], [Op::RemoveCellMark { .. }]));
    assert!(!selection_has(&after(&marked, &tx), &range, MarkKind::Italic));
    assert_eq!(toggle_mark(&doc, &caret(key(0, 2), 1), MarkKind::Bold, None), None, "a caret");
}

#[test]
fn a_mark_over_cells_takes_in_all_their_text_in_one_transaction() {
    let mut doc = doc();
    doc.apply(&Op::ReplaceCellText {
        table: TABLE,
        cell: key(1, 1),
        range: 0..3,
        with: InlineText::new(),
    })
    .unwrap();
    let selection = cells(&[0, 1], &[0, 1]);
    let tx = toggle_mark(&doc, &selection, MarkKind::Bold, None).expect("marked");
    assert_eq!(tx.ops.len(), 3, "the empty cell takes no mark");
    let marked = after(&doc, &tx);
    assert!(selection_has(&marked, &selection, MarkKind::Bold));
    let tx = toggle_mark(&marked, &selection, MarkKind::Bold, None).expect("unmarked");
    assert!(tx.ops.iter().all(|op| matches!(op, Op::RemoveCellMark { .. })));
}

#[test]
fn links_and_colors_in_a_cell() {
    let doc = doc();
    let range = Selection::cell_range(TABLE, key(0, 0), 0, 3);
    let linked = after(&doc, &set_link(&doc, &range, Some("https://example.com")).unwrap());
    assert_eq!(
        selection_value(&linked, &range, MarkKind::Link).as_deref(),
        Some("https://example.com")
    );
    let unlinked = after(&linked, &set_link(&linked, &range, None).unwrap());
    assert_eq!(selection_value(&unlinked, &range, MarkKind::Link), None);
    let colored = after(&doc, &set_color(&doc, &range, Some("red")).unwrap());
    assert_eq!(selection_value(&colored, &range, MarkKind::Color).as_deref(), Some("red"));
    let lit = after(&doc, &toggle_highlight(&doc, &range, "yellow").unwrap());
    assert!(selection_has(&lit, &range, MarkKind::Highlight));
}

#[test]
fn select_all_grows_from_the_cell_to_every_cell_to_the_document() {
    let doc = doc();
    let first = select_all(&doc, &caret(key(1, 1), 1)).unwrap();
    assert_eq!(first, Selection::cell_range(TABLE, key(1, 1), 0, 3));
    let second = select_all(&doc, &first).unwrap();
    assert_eq!(second, cells(&[0, 1, 2], &[0, 1, 2]));
    let third = select_all(&doc, &second).unwrap();
    assert_eq!(third, Selection::Blocks(doc.root().to_vec()));
    assert_eq!(select_all(&doc, &cells(&[0], &[0])).unwrap(), second, "some cells: all of them");
}

#[test]
fn escape_lifts_one_level_in_a_table() {
    let doc = doc();
    let cell = lift_selection(&doc, &caret(key(2, 1), 1)).unwrap();
    assert_eq!(cell, cells(&[2], &[1]));
    assert_eq!(lift_selection(&doc, &cell), Some(Selection::Blocks(vec![TABLE])));
}

#[test]
fn copying_text_in_a_cell_copies_it_as_text() {
    let doc = doc();
    let range = Selection::cell_range(TABLE, key(1, 2), 0, 2);
    let fragment = copy_fragment(&doc, &range).expect("a fragment");
    let first = fragment.get(fragment.root()[0]).unwrap();
    assert!(first.kind.is(kinds::PARAGRAPH));
    assert_eq!(first.content.text(), "1.");
    assert!(copy_fragment(&doc, &caret(key(1, 2), 1)).is_none(), "a caret copies nothing");
}

#[test]
fn block_commands_do_not_reach_through_a_cell() {
    let doc = doc();
    for selection in [caret(key(0, 0), 0), cells(&[0], &[0, 1])] {
        assert_eq!(indent(&doc, &selection), None);
        assert_eq!(move_down(&doc, &selection), None);
        assert_eq!(convert_block(&doc, &selection, kinds::HEADING, &Props::new()), None);
        assert_eq!(set_tune(&doc, &selection, "background", Some(PropValue::from("red"))), None);
        assert!(selection_ranges(&doc, &selection).is_empty());
    }
}
