// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tables in Markdown: pipe tables read only with a table type, the
//! readable mode, and what the lossless mode writes.

use editor_formats::{FormSet, MarkdownMode, from_markdown, to_markdown, to_markdown_with};
use editor_model::*;

use crate::support::*;

fn readable(doc: &Document) -> String {
    to_markdown_with(doc, MarkdownMode::Readable, &FormSet::default())
}

#[test]
fn pipe_tables_are_read_only_with_a_table_type() {
    let text = "| a | b |\n| - | - |\n| 1 | 2 |\n";
    let doc = from_markdown(text, plain(), &mut SeqIds::new(1));
    assert_eq!(doc.len(), 1);
    let block = doc.get(doc.root()[0]).unwrap();
    assert!(block.kind.is(kinds::PARAGRAPH));
    let doc = from_md(text);
    assert_eq!(texts(only_table(&doc)), [["a", "b"], ["1", "2"]]);
    assert!(doc.get(doc.root()[0]).unwrap().props.is_empty(), "header_row true by default");
}

#[test]
fn the_readable_mode_writes_every_table_as_a_pipe_table() {
    let mut columns = columns(2);
    columns[1] = columns[1].width(12.0).align(Align::Center);
    let props = [("header_row", PropValue::Bool(false)), ("header_column", PropValue::Bool(true))];
    let doc = grid_doc(&[&["Name", "Total"], &["two\nlines", "a | b"]], columns, &props);
    let text = readable(&doc);
    assert_eq!(text, "| Name | Total |\n| --- | :---: |\n| two<br>lines | a \\| b |\n");
    // It reads back as a table with the same cells and a header row.
    let back = from_md(&text);
    assert_eq!(texts(only_table(&back)), [["Name", "Total"], ["two\nlines", "a | b"]]);
    assert!(to_markdown(&doc).starts_with("```isonomic:table\n"), "lossless keeps it all");
}

#[test]
fn an_empty_table_writes_nothing_in_the_readable_mode() {
    for (rows, columns) in [(&[][..], columns(2)), (&[&["a"][..]][..], Vec::new())] {
        let mut doc = grid_doc(rows, columns, &[]);
        let after = BlockDraft::new(BlockId(1), kinds::PARAGRAPH).text(InlineText::plain("x"));
        doc.apply(&Op::InsertBlock { parent: None, index: 1, block: after }).unwrap();
        assert_eq!(readable(&doc), "x\n");
        assert!(to_markdown(&doc).starts_with("```isonomic:table\n"));
    }
}

#[test]
fn a_table_that_fits_is_written_as_a_pipe_table_and_reads_back() {
    let doc = grid_doc(&[&["Name", "Total"], &["*a* | `b|c`", ""]], columns(2), &[]);
    let text = to_markdown(&doc);
    assert_eq!(text, "| Name | Total |\n| --- | --- |\n| \\*a\\* \\| \\`b\\|c\\` ||\n");
    let back = from_md(&text);
    assert_eq!(texts(only_table(&back)), texts(only_table(&doc)));
    assert_eq!(to_markdown(&back), text);
}

#[test]
fn a_table_nested_past_the_depth_limit_goes_in_at_the_deepest_level() {
    let limits = Limits { depth: 2, ..Limits::default() };
    let text = "- a\n  - b\n    | x |\n    | - |\n";
    let read =
        editor_formats::from_markdown_with_limits(text, tables(), &mut SeqIds::new(1), limits)
            .unwrap();
    let doc = read.doc;
    let item = doc.root()[0];
    let children = doc.children(Some(item));
    assert_eq!(children.len(), 2, "the item and the table under the first item");
    assert!(doc.get(children[1]).unwrap().content.table().is_some());
}

/// A fixed-seed generator, so the test is the same on every run.
pub struct Seeded(pub u64);

impl Seeded {
    pub fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

#[test]
fn any_text_with_pipes_reads_without_panic_and_writes_again() {
    let pieces = [
        "|", "\\|", "\\", "-", ":", " ", "a", "`", "*", "<br>", "\n", "\n\n", "- ", "  ", "é",
        "```", "\t", "> ", "#",
    ];
    let mut rng = Seeded(0x9_1be5);
    for case in 0..3000 {
        let text: String = (0..rng.below(40)).map(|_| pieces[rng.below(pieces.len())]).collect();
        let doc = from_md(&text);
        let written = to_markdown(&doc);
        let again = from_md(&written);
        assert_eq!(again.len(), doc.len(), "case {case}: {text:?} wrote {written:?}");
        let _ = readable(&doc);
        let _ = editor_formats::to_html(&doc);
        let _ = editor_formats::to_plain_text(&doc);
    }
}

#[test]
fn a_block_of_another_type_with_table_content_is_written_as_a_fence() {
    let mut registry = Registry::new();
    registry
        .register(BlockSchema::new(kinds::PARAGRAPH, ContentKind::Inline, ChildPolicy::Any))
        .unwrap();
    registry.register(BlockSchema::new("grid", ContentKind::Table, ChildPolicy::None)).unwrap();
    let registry = std::sync::Arc::new(registry);
    let mut doc = Document::new(registry.clone());
    let draft = TableDraft::new(vec![RowId(1)], vec![Column::new(ColumnId(1))])
        .cell(CellKey::new(RowId(1), ColumnId(1)), InlineText::plain("x"));
    let block = BlockDraft::new(TABLE, "grid").table(draft);
    doc.apply(&Op::InsertBlock { parent: None, index: 0, block }).unwrap();
    let text = to_markdown(&doc);
    assert!(text.starts_with("```isonomic:grid\n"), "{text}");
    let back = from_markdown(&text, registry, &mut SeqIds::new(1));
    assert!(back.get(TABLE).unwrap().kind.is("grid"));
    assert_eq!(back.get(TABLE).unwrap().content, doc.get(TABLE).unwrap().content);
}
