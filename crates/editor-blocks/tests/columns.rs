// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Columns: dragging blocks beside others, the shares of the width, and
//! how columns are written.

mod common;

use std::sync::Arc;

use common::Session;
use editor_blocks::{normalizer, standard_registry};
use editor_commands::{self as cmd, DropPlace, Side};
use editor_formats::{
    FormSet, MarkdownMode, from_json, from_markdown, to_html, to_json_string, to_markdown,
    to_markdown_with, to_plain_text,
};
use editor_model::*;

fn read(markdown: &str) -> Document {
    from_markdown(markdown, Arc::new(standard_registry()), &mut SeqIds::new(1))
}

fn blocks(ids: &[BlockId]) -> Selection {
    Selection::Blocks(ids.to_vec())
}

/// The document after a transaction and the normalization pass.
fn after(doc: &Document, tx: Option<Transaction>) -> Document {
    let tx = tx.expect("a transaction");
    let mut doc = doc.clone();
    let mut changes = Changes::default();
    for op in &tx.ops {
        doc.apply(op).unwrap();
        changes.record(op);
    }
    let repairs = (normalizer())(&doc, &changes, &mut SeqIds::new(9000));
    for op in &repairs {
        doc.apply(op).unwrap();
    }
    doc
}

fn kind(doc: &Document, id: BlockId) -> &str {
    doc.get(id).unwrap().kind.as_str()
}

fn text(doc: &Document, id: BlockId) -> &str {
    doc.get(id).unwrap().content.text()
}

/// The text of each column's blocks, column by column.
fn columns(doc: &Document, list: BlockId) -> Vec<Vec<String>> {
    assert_eq!(kind(doc, list), kinds::COLUMN_LIST);
    doc.children(Some(list))
        .iter()
        .map(|column| {
            assert_eq!(kind(doc, *column), kinds::COLUMN);
            doc.children(Some(*column)).iter().map(|id| text(doc, *id).to_owned()).collect()
        })
        .collect()
}

#[test]
fn a_block_dragged_beside_another_makes_two_columns() {
    let doc = read("one\n\ntwo\n\nthree\n");
    let [one, two, three] = doc.root()[..] else { panic!("three blocks") };
    let ids = &mut SeqIds::new(500);

    let right = after(&doc, cmd::move_beside(&doc, &blocks(&[three]), one, Side::After, ids));
    let list = right.root()[0];
    assert_eq!(columns(&right, list), [vec!["one"], vec!["three"]]);
    assert_eq!(text(&right, right.root()[1]), "two");

    let left = after(&doc, cmd::move_beside(&doc, &blocks(&[three]), one, Side::Before, ids));
    assert_eq!(columns(&left, left.root()[0]), [vec!["three"], vec!["one"]]);

    // Several blocks go together into one new column.
    let both = after(&doc, cmd::move_beside(&doc, &blocks(&[two, three]), one, Side::After, ids));
    assert_eq!(columns(&both, both.root()[0]), [vec!["one"], vec!["two", "three"]]);
    let tx = cmd::move_beside(&doc, &blocks(&[two, three]), one, Side::After, ids).unwrap();
    assert_eq!(tx.selection, Some(blocks(&[two, three])), "the blocks come out selected");
}

#[test]
fn beside_a_block_in_a_column_adds_a_column_to_that_list() {
    let doc = read("one\n\ntwo\n\nthree\n\nfour\n");
    let [one, two, three, four] = doc.root()[..] else { panic!("four blocks") };
    let ids = &mut SeqIds::new(500);
    let doc = after(&doc, cmd::move_beside(&doc, &blocks(&[two]), one, Side::After, ids));
    let list = doc.root()[0];
    let doc = after(&doc, cmd::move_beside(&doc, &blocks(&[three]), two, Side::Before, ids));
    assert_eq!(columns(&doc, list), [vec!["one"], vec!["three"], vec!["two"]]);
    // Beside the column itself, too.
    let last = *doc.children(Some(list)).last().unwrap();
    let doc = after(&doc, cmd::move_beside(&doc, &blocks(&[four]), last, Side::After, ids));
    assert_eq!(columns(&doc, list), [vec!["one"], vec!["three"], vec!["two"], vec!["four"]]);
}

#[test]
fn a_column_left_empty_goes_and_a_lone_column_gives_its_blocks_back() {
    let doc = read("one\n\ntwo\n\nthree\n\nafter\n");
    let [one, two, three, _] = doc.root()[..] else { panic!("four blocks") };
    let ids = &mut SeqIds::new(500);
    let doc = after(&doc, cmd::move_beside(&doc, &blocks(&[two]), one, Side::After, ids));
    let doc = after(&doc, cmd::move_beside(&doc, &blocks(&[three]), two, Side::After, ids));
    let list = doc.root()[0];
    assert_eq!(doc.children(Some(list)).len(), 3);

    // Moving a column's only block to another column removes it.
    let moved = after(&doc, cmd::move_beside(&doc, &blocks(&[three]), one, Side::Before, ids));
    assert_eq!(columns(&moved, list), [vec!["three"], vec!["one"], vec!["two"]]);

    // Dragging blocks out of the list empties columns; a list left with
    // one column gives its blocks back, where the list was.
    let tail = *doc.root().last().unwrap();
    let out = after(&doc, cmd::move_blocks(&doc, &blocks(&[three]), DropPlace::After(tail)));
    assert_eq!(columns(&out, list), [vec!["one"], vec!["two"]]);
    let out = after(&out, cmd::move_blocks(&out, &blocks(&[two]), DropPlace::After(tail)));
    assert!(!out.contains(list), "the list is gone");
    let texts: Vec<&str> = out.root().iter().map(|id| text(&out, *id)).collect();
    assert_eq!(texts, ["one", "after", "two", "three"]);
}

#[test]
fn what_cannot_go_beside_is_refused() {
    let doc = read("- one\n  - inner\n- two\n");
    let [one, two] = doc.root()[..] else { panic!("two items") };
    let inner = doc.children(Some(one))[0];
    let ids = &mut SeqIds::new(500);
    assert!(!cmd::can_place_beside(&doc, &blocks(&[one]), inner), "beside what it holds");
    assert!(!cmd::can_place_beside(&doc, &blocks(&[one]), one), "beside itself");
    assert!(!cmd::can_place_beside(&doc, &blocks(&[]), two));
    assert!(cmd::move_beside(&doc, &blocks(&[two]), BlockId(0xdead), Side::After, ids).is_none());

    // No more than six columns side by side.
    let doc = read("a\n\nb\n\nc\n\nd\n\ne\n\nf\n\ng\n");
    let all = doc.root().to_vec();
    let mut doc = after(&doc, cmd::move_beside(&doc, &blocks(&[all[1]]), all[0], Side::After, ids));
    for at in 2..6 {
        doc =
            after(&doc, cmd::move_beside(&doc, &blocks(&[all[at]]), all[at - 1], Side::After, ids));
    }
    assert_eq!(doc.children(Some(doc.root()[0])).len(), 6);
    assert!(!cmd::can_place_beside(&doc, &blocks(&[all[6]]), all[5]));
    // A table goes in no column, and is not wrapped in one.
    let tables = read("| a |\n|---|\n| b |\n\nnext\n");
    let [table, next] = tables.root()[..] else { panic!("a table and a paragraph") };
    assert!(!cmd::can_place_beside(&tables, &blocks(&[table]), next));
    assert!(!cmd::can_place_beside(&tables, &blocks(&[next]), table));
    // A column cannot itself be dragged beside a block.
    let column = doc.children(Some(doc.root()[0]))[0];
    assert!(!cmd::can_place_beside(&doc, &blocks(&[column]), all[6]));
}

#[test]
fn widths_are_kept_scaled_and_cleared_when_a_column_is_added() {
    let doc = read("one\n\ntwo\n\nthree\n");
    let [one, two, three] = doc.root()[..] else { panic!("three blocks") };
    let ids = &mut SeqIds::new(500);
    let doc = after(&doc, cmd::move_beside(&doc, &blocks(&[two]), one, Side::After, ids));
    let list = doc.root()[0];
    assert_eq!(cmd::column_shares(&doc, list), [0.5, 0.5]);

    let doc = after(&doc, cmd::set_column_widths(&doc, list, &[3.0, 1.0]));
    assert_eq!(cmd::column_shares(&doc, list), [0.75, 0.25]);
    // A share is never under the least one, and the same widths change
    // nothing.
    let narrow = after(&doc, cmd::set_column_widths(&doc, list, &[1.0, 0.001]));
    let shares = cmd::column_shares(&narrow, list);
    assert!(shares[1] >= 0.09 && (shares.iter().sum::<f64>() - 1.0).abs() < 1e-9, "{shares:?}");
    assert!(cmd::set_column_widths(&doc, list, &[0.75, 0.25]).is_none());
    assert!(cmd::set_column_widths(&doc, list, &[1.0]).is_none(), "one share for two");
    assert!(cmd::set_column_widths(&doc, list, &[f64::NAN, 1.0]).is_none());
    assert!(cmd::set_column_widths(&doc, one, &[1.0]).is_none(), "not a list");

    // A new column makes the shares even again.
    let doc = after(&doc, cmd::move_beside(&doc, &blocks(&[three]), two, Side::After, ids));
    let shares = cmd::column_shares(&doc, list);
    assert!(shares.iter().all(|share| (share - 1.0 / 3.0).abs() < 1e-9), "{shares:?}");
}

#[test]
fn widths_survive_a_save_and_a_column_outside_a_list_is_repaired() {
    let mut s = Session::new(1);
    s.type_text("one");
    s.enter();
    s.type_text("two");
    let doc = s.doc();
    let [one, two, ..] = doc.root()[..] else { panic!("two blocks") };
    let mut ids = SeqIds::new(700);
    assert!(s.run(cmd::move_beside(&doc, &blocks(&[two]), one, Side::After, &mut ids)));
    let list = s.doc().root()[0];
    assert!(s.run(cmd::set_column_widths(&s.doc(), list, &[2.0, 1.0])));
    let reopened = Session::join(&s, 2);
    let shares = cmd::column_shares(&reopened.doc(), list);
    assert!((shares[0] - 2.0 / 3.0).abs() < 1e-3, "{shares:?}");
    // One undo step takes the widths back, another the columns.
    s.undo();
    assert_eq!(cmd::column_shares(&s.doc(), list), [0.5, 0.5]);
    s.undo();
    assert!(!s.doc().contains(list));

    // A column moved out of its list gives its blocks to where it lands.
    assert!(s.run(cmd::move_beside(&s.doc(), &blocks(&[two]), one, Side::After, &mut ids)));
    let doc = s.doc();
    let column = doc.children(Some(doc.root()[0]))[1];
    let tx =
        Transaction::new(Intent::Command).op(Op::MoveBlock { id: column, parent: None, index: 1 });
    assert!(s.run(Some(tx)));
    let doc = s.doc();
    assert!(!doc.contains(column));
    assert!(doc.root().contains(&two), "its block is at the top level");
}

/// Two columns, the second twice as wide, and a paragraph after them.
fn two_columns() -> Document {
    let doc = read("left\n\nright\n\nafter\n");
    let [left, right, _] = doc.root()[..] else { panic!("three blocks") };
    let ids = &mut SeqIds::new(500);
    let doc = after(&doc, cmd::move_beside(&doc, &blocks(&[right]), left, Side::After, ids));
    let list = doc.root()[0];
    after(&doc, cmd::set_column_widths(&doc, list, &[1.0, 2.0]))
}

#[test]
fn readable_markdown_writes_the_columns_one_after_another() {
    let doc = two_columns();
    let readable = to_markdown_with(&doc, MarkdownMode::Readable, &FormSet::default());
    assert_eq!(readable, "left\n\nright\n\nafter\n");
    assert_eq!(to_plain_text(&doc), "left\nright\nafter\n");
}

#[test]
fn columns_round_trip_through_markdown_and_json_with_their_widths() {
    let doc = two_columns();
    let list = doc.root()[0];
    let registry = Arc::new(standard_registry());
    let back = from_markdown(&to_markdown(&doc), registry.clone(), &mut SeqIds::new(1));
    assert_eq!(columns(&back, back.root()[0]), [vec!["left"], vec!["right"]]);
    let shares = cmd::column_shares(&back, back.root()[0]);
    assert!((shares[1] - 2.0 / 3.0).abs() < 1e-3, "{shares:?}");
    let back = from_json(&to_json_string(&doc), registry, Limits::default()).unwrap();
    assert_eq!(cmd::column_shares(&back, list), cmd::column_shares(&doc, list));
}

#[test]
fn html_writes_a_row_of_columns_as_wide_as_their_shares() {
    let html = to_html(&two_columns());
    assert!(html.contains("<div data-block-type=\"column_list\" style=\"display:flex"), "{html}");
    assert!(html.contains("flex:0 0 33.3%") && html.contains("flex:0 0 66.7%"), "{html}");
    assert!(html.contains("<p>left</p>") && html.contains("<p>right</p>"), "{html}");
}
