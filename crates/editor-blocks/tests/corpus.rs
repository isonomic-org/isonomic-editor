// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fixture documents with golden outputs. Set `UPDATE_GOLDEN=1` to
//! rewrite the golden files after an intended format change.

use std::path::PathBuf;
use std::sync::Arc;

use editor_blocks::standard_registry;
use editor_formats::*;
use editor_model::*;

fn corpus(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../corpus").join(name)
}

fn golden(name: &str, actual: &str) {
    let path = corpus(name);
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, actual).unwrap();
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(actual, expected, "{name} differs; see the note at the top of this file");
}

#[test]
fn the_tour_matches_its_golden_outputs() {
    let source = std::fs::read_to_string(corpus("tour.md")).unwrap();
    let doc = from_markdown(&source, Arc::new(standard_registry()), &mut SeqIds::new(1));
    assert_eq!(to_markdown(&doc), source, "the tour is already in canonical Markdown");
    golden("tour.json", &to_json_string(&doc));
    golden("tour.html", &to_html(&doc));
    golden("tour.txt", &to_plain_text(&doc));
}

/// The standard set with a `table` type of its own: the standard set
/// takes one in a later step.
fn with_tables() -> Arc<Registry> {
    let mut registry = standard_registry();
    let table = BlockSchema::new("table", ContentKind::Table, ChildPolicy::None)
        .prop(PropDef::new("header_row", PropType::Bool, PropValue::Bool(true)))
        .prop(PropDef::new("header_column", PropType::Bool, PropValue::Bool(false)));
    registry.register(table).unwrap();
    Arc::new(registry)
}

fn insert(doc: &mut Document, parent: Option<BlockId>, block: BlockDraft) {
    let index = doc.children(parent).len();
    doc.apply(&Op::InsertBlock { parent, index, block }).unwrap();
}

/// Two tables: one at the top with settings, marks, an atom, an empty
/// cell and a removed row and column; one under a list item.
fn tables_doc() -> Document {
    let mut doc = Document::new(with_tables());
    let mut ids = SeqIds::new(7);
    let mut id = || ids.next_id();
    let (heading, first, item, second, last) = (id(), id(), id(), id(), id());
    let (r0, r1, r2, gone) = (RowId(id().0), RowId(id().0), RowId(id().0), RowId(id().0));
    let (c0, c1, removed) = (ColumnId(id().0), ColumnId(id().0), ColumnId(id().0));
    let heading_text = InlineText::plain("Tables");
    insert(
        &mut doc,
        None,
        BlockDraft::new(heading, kinds::HEADING).prop("level", 2).text(heading_text),
    );
    let mut fruit = InlineText::plain("Pears and \u{FFFC}");
    let atom = Atom { kind: "mention".into(), attrs: [("label".into(), "Ada".into())].into() };
    fruit.replace(10..13, &InlineText::atom(atom, Marks::default())).unwrap();
    fruit.add_mark(0..5, &Mark::new(MarkKind::Bold, None)).unwrap();
    let draft = TableDraft::new(
        vec![r0, r1, gone, r2],
        vec![
            Column::new(c0).width(14.0),
            Column::new(removed),
            Column::new(c1).align(Align::Right),
        ],
    )
    .cell(CellKey::new(r0, c0), InlineText::plain("Name"))
    .cell(CellKey::new(r0, c1), InlineText::plain("Total"))
    .cell(CellKey::new(r1, c0), fruit)
    .cell(CellKey::new(r1, c1), InlineText::plain("12"))
    .cell(CellKey::new(r1, removed), InlineText::plain("not written"))
    .cell(CellKey::new(gone, c0), InlineText::plain("not written"))
    .cell(CellKey::new(r2, c0), InlineText::plain("line\nbreak"));
    insert(
        &mut doc,
        None,
        BlockDraft::new(first, "table").prop("header_column", true).table(draft),
    );
    doc.apply(&Op::RemoveRow { table: first, row: gone }).unwrap();
    doc.apply(&Op::RemoveColumn { table: first, column: removed }).unwrap();
    insert(
        &mut doc,
        None,
        BlockDraft::new(item, kinds::BULLETED).text(InlineText::plain("A list item")),
    );
    let small = TableDraft::new(vec![r0], vec![Column::new(c0)])
        .cell(CellKey::new(r0, c0), InlineText::plain("x"));
    insert(
        &mut doc,
        Some(item),
        BlockDraft::new(second, "table").prop("header_row", false).table(small),
    );
    insert(
        &mut doc,
        None,
        BlockDraft::new(last, kinds::PARAGRAPH).text(InlineText::plain("After")),
    );
    doc
}

#[test]
fn tables_match_their_golden_canonical_json() {
    let doc = tables_doc();
    let text = to_json_string(&doc);
    golden("tables.json", &text);
    golden("tables.md", &to_markdown(&doc));
    golden(
        "tables.readable.md",
        &to_markdown_with(&doc, MarkdownMode::Readable, &FormSet::default()),
    );
    golden("tables.html", &to_html(&doc));
    golden("tables.txt", &to_plain_text(&doc));
    let back = from_json(&text, with_tables(), Limits::default()).unwrap();
    assert_eq!(to_json_string(&back), text, "read and written again");
    for id in doc.flat() {
        assert_eq!(back.get(id), doc.get(id));
    }
}

#[test]
fn a_reader_that_knows_no_tables_writes_the_fixture_back_byte_for_byte() {
    let text = std::fs::read_to_string(corpus("tables.json")).unwrap();
    let registry = Arc::new(standard_registry());
    assert!(!registry.is_known(&BlockKind::new("table")));
    let doc = from_json(&text, registry, Limits::default()).unwrap();
    assert_eq!(doc.len(), 5);
    assert_eq!(to_json_string(&doc), text);
}

#[test]
fn a_damaged_table_reads_as_its_golden_output() {
    let text = std::fs::read_to_string(corpus("tables-damaged.json")).unwrap();
    let doc = from_json(&text, with_tables(), Limits::default()).unwrap();
    golden("tables-damaged.out.json", &to_json_string(&doc));
}
