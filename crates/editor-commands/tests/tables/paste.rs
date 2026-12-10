// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Copy and paste of cells (B41): selected cells copy as a table of
//! their own, a paste into cells goes in cell by cell and adds rows and
//! columns at the end, a compact editor takes a table as paragraphs,
//! and a paste past any limit is refused whole.

use editor_commands::*;
use editor_model::*;

use crate::support::TABLE;
use crate::support::*;

fn grid(rows: &[&[&str]]) -> Grid {
    rows.iter().map(|row| row.iter().map(|text| InlineText::plain(text)).collect()).collect()
}

#[test]
fn selected_cells_copy_as_a_table_of_their_own() {
    let mut doc = doc();
    let mut setting = Column::new(col(2));
    setting.align = Some(Align::Right);
    let set = Op::SetColumn {
        table: TABLE,
        column: col(2),
        set: ColumnSetting::Align(Some(Align::Right)),
    };
    doc.apply(&set).unwrap();
    doc.apply(&Op::SetProp {
        id: TABLE,
        key: "header_column".into(),
        value: Some(PropValue::Bool(true)),
    })
    .unwrap();
    // The head first: the copy still lists rows and columns in table order.
    let copy = copy_fragment(&doc, &cells(&[2, 1], &[2, 1])).expect("a copy");
    let [only] = copy.root() else { panic!("one block") };
    assert_eq!(*only, TABLE, "the copy keeps its IDs");
    let block = copy.get(*only).unwrap();
    let table = block.content.table().unwrap();
    assert_eq!(table.rows(), &[row(1), row(2)]);
    let columns: Vec<_> = table.columns().iter().map(|c| c.id).collect();
    assert_eq!(columns, vec![col(1), col(2)]);
    assert_eq!(table.columns()[1], setting, "with its column settings");
    assert_eq!(table.cell(key(2, 1)).map(InlineText::text), Some("2.1"));
    assert_eq!(table.cell(key(0, 1)), None, "only the selected cells");
    assert!(block.props.get("header_column").is_none(), "its first column is not copied");
    // With the first row and column among them, the headers come along.
    let copy = copy_fragment(&doc, &cells(&[0], &[0])).unwrap();
    let block = copy.get(copy.root()[0]).unwrap();
    assert_eq!(block.props.get("header_column"), Some(&PropValue::Bool(true)));
}

#[test]
fn a_grid_goes_in_from_the_top_left_selected_cell_and_adds_rows_and_columns() {
    let doc = doc();
    let pasted = grid(&[&["a", "b", "c"], &["d"], &["e"]]);
    let tx = table_paste_grid(&doc, &cells(&[2, 1], &[2, 1]), &pasted, &mut ids()).unwrap();
    assert_eq!(tx.intent, Intent::Paste);
    let out = after(&doc, &tx);
    let table = table(&out);
    assert_eq!((table.rows().len(), table.columns().len()), (4, 4));
    assert_eq!((text(&out, key(1, 1)), text(&out, key(1, 2))), ("a", "b"));
    assert_eq!(text(&out, key(2, 1)), "d");
    assert_eq!(text(&out, key(2, 2)), "", "a short row clears the rest of its width");
    assert_eq!(text(&out, key(0, 1)), "0.1", "nothing above it changes");
    let added = (table.rows()[3], table.columns()[3].id);
    assert_eq!(text(&out, CellKey::new(row(1), added.1)), "c");
    assert_eq!(text(&out, CellKey::new(added.0, col(1))), "e");
    let Some(Selection::Cells { rows, columns, .. }) = tx.selection else { panic!() };
    assert_eq!(rows, vec![row(1), row(2), added.0], "the cells pasted into end selected");
    assert_eq!(columns, vec![col(1), col(2), added.1]);
    assert!(!(0..3).map(row).any(|r| r == added.0), "added rows have fresh IDs");
}

#[test]
fn a_paste_into_cells_is_one_transaction_that_undoes_as_one() {
    let doc = doc();
    let tx = table_paste_grid(&doc, &caret(key(2, 2), 0), &grid(&[&["x", "y"]]), &mut ids());
    let tx = tx.unwrap();
    assert!(matches!(tx.ops[..], [Op::InsertColumn { .. }, Op::ReplaceCellText { .. }, ..]));
    assert_eq!(table(&after(&doc, &tx)).columns().len(), 4);
}

#[test]
fn one_text_block_goes_into_the_anchor_cell_and_more_go_in_as_lines() {
    let doc = doc();
    let mut fragment = Document::new(registry());
    let block = BlockDraft::new(BlockId(1), kinds::PARAGRAPH).text(InlineText::plain("new"));
    fragment.apply(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
    let tx = table_paste(&doc, &cells(&[1, 2], &[0, 1]), &fragment, &mut ids()).unwrap();
    let out = after(&doc, &tx);
    assert_eq!((text(&out, key(1, 0)), text(&out, key(2, 1))), ("new", "2.1"));
    assert_eq!(tx.selection, Some(caret(key(1, 0), 3)));
    let block = BlockDraft::new(BlockId(2), kinds::HEADING).text(InlineText::plain("two"));
    fragment.apply(&Op::InsertBlock { parent: None, index: 1, block }).unwrap();
    let tx = table_paste(&doc, &caret(key(0, 0), 1), &fragment, &mut ids()).unwrap();
    assert_eq!(text(&after(&doc, &tx), key(0, 0)), "0new\ntwo.0");
    assert_eq!(tx.selection, Some(caret(key(0, 0), 8)));
}

#[test]
fn a_compact_editor_takes_a_table_as_a_paragraph_per_row() {
    let doc = doc();
    let copy = copy_fragment(&doc, &cells(&[0, 1], &[0, 1])).unwrap();
    let held = restrict_fragment(&copy, &|kind| kind == kinds::PARAGRAPH);
    let texts: Vec<_> =
        held.flat().iter().map(|id| held.get(*id).unwrap().content.text().to_owned()).collect();
    assert_eq!(texts, vec!["0.0\t0.1", "1.0\t1.1"]);
}

/// Whether `tx` would leave the document as it was: refused by the
/// command or by the model, whole.
fn refused(doc: &Document, tx: Option<Transaction>) -> bool {
    let Some(tx) = tx else { return true };
    let mut out = doc.clone();
    tx.ops.iter().any(|op| out.apply(op).is_err())
}

#[test]
fn a_paste_past_any_limit_changes_nothing() {
    let at = caret(key(2, 2), 0);
    let cases: Vec<(&str, Limits, Grid)> = vec![
        ("rows", Limits { table_rows: 4, ..Limits::default() }, grid(&[&["a"], &["b"], &["c"]])),
        ("columns", Limits { table_columns: 4, ..Limits::default() }, grid(&[&["a", "b", "c"]])),
        ("cell text", Limits { cell_text_bytes: 4, ..Limits::default() }, grid(&[&["abcde"]])),
        ("table cells", Limits { table_cells: 9, ..Limits::default() }, grid(&[&["a", "b"]])),
        (
            "document cells",
            Limits { document_cells: 9, ..Limits::default() },
            grid(&[&["a"], &["b"]]),
        ),
        ("paste bytes", Limits { paste_bytes: 3, ..Limits::default() }, grid(&[&["ab", "cd"]])),
    ];
    for (name, limits, pasted) in cases {
        let doc = doc_with_limits(draft(3, 3), limits);
        let tx = table_paste_grid(&doc, &at, &pasted, &mut ids());
        assert!(refused(&doc, tx), "{name}: refused whole");
    }
    let doc = doc_with_limits(draft(3, 3), Limits { paste_bytes: 3, ..Limits::default() });
    assert_eq!(table_paste_plain(&doc, &at, "abcd"), None, "paste as plain text too");
    let doc = doc_with_limits(draft(3, 3), Limits { cell_runs: 2, ..Limits::default() });
    let mut marked = InlineText::plain("abc");
    for (at, kind) in [(0, MarkKind::Bold), (1, MarkKind::Italic), (2, MarkKind::Code)] {
        marked.add_mark(at..at + 1, &Mark::new(kind, None)).unwrap();
    }
    let tx = table_paste_grid(&doc, &caret(key(0, 0), 0), &[vec![marked]], &mut ids());
    assert!(refused(&doc, tx), "cell runs: refused whole");
}

#[test]
fn text_with_a_tab_is_a_grid_and_text_without_one_is_not() {
    assert_eq!(tab_grid("a\tb\r\nc\n"), Some(grid(&[&["a", "b"], &["c"]])));
    assert_eq!(tab_grid("a b\nc"), None);
}
