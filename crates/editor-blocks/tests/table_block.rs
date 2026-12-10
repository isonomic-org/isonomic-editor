// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The table block in the standard set: its schema, its insert menu
//! row, its commands under their standard names, its formats with the
//! standard registry, and the refusal of an app's type that holds a
//! table.

mod common;

use std::sync::Arc;

use common::Session;
use editor_blocks::{BlockSpec, Specs, search_menu, standard, standard_registry};
use editor_commands::{self as cmd, CommandCx, Commands, TABLE_COMMANDS};
use editor_formats::{from_json, from_markdown, to_json_string, to_markdown};
use editor_model::*;
use editor_store::Store;

/// Types `typed` in a new session and chooses the menu's first row
/// for `query`, which must be the table's.
fn table_from_menu(typed: &str) -> (Session, BlockId) {
    let mut s = Session::new(1);
    s.type_text(typed);
    let doc = s.doc();
    let block = s.selection.head().unwrap().block;
    // Where the slash is in the block's text, after any input rule.
    let slash = doc.get(block).unwrap().content.text().rfind('/').unwrap();
    let from = Position::new(block, slash);
    let query = cmd::menu_query(&doc, &s.selection, from).unwrap();
    let entries = search_menu(&standard(), &query);
    assert_eq!(entries[0].title, "Table", "the table is the first row for {query:?}");
    assert_eq!(entries[0].kind, kinds::TABLE);
    let entry = &entries[0];
    let tx =
        cmd::choose_menu_entry(&doc, &s.selection, from, entry.kind, &entry.props, s.store.ids());
    assert!(s.run(tx));
    (s, block)
}

fn table(doc: &Document, id: BlockId) -> Arc<Table> {
    match &doc.get(id).unwrap().content {
        Content::Table(table) => table.clone(),
        other => panic!("not a table: {other:?}"),
    }
}

#[test]
fn the_standard_set_has_the_table_schema() {
    let registry = standard_registry();
    let schema = registry.get(&BlockKind::new(kinds::TABLE)).expect("the table is standard");
    assert_eq!(schema.content, ContentKind::Table);
    assert_eq!(schema.children, ChildPolicy::None);
    let props: Vec<_> = schema.props.iter().map(|def| (def.name.as_str(), &def.default)).collect();
    assert_eq!(
        props,
        [("header_row", &PropValue::Bool(true)), ("header_column", &PropValue::Bool(false))]
    );
    assert!(schema.tunes.takes("background"));
    assert!(!schema.tunes.takes("align"));
}

#[test]
fn a_table_from_the_menu_takes_the_place_of_an_empty_paragraph() {
    let (mut s, paragraph) = table_from_menu("/tab");
    let doc = s.doc();
    // The paragraph went; the one after the table is the document's
    // last block of text, which normalization keeps.
    assert_eq!(doc.root().len(), 2, "{:?}", doc.root());
    let id = doc.root()[0];
    assert!(doc.get(doc.root()[1]).unwrap().kind.is(kinds::PARAGRAPH));
    assert_ne!(id, paragraph, "a new block, with an ID of its own");
    assert!(!doc.contains(paragraph));
    let block = doc.get(id).unwrap();
    assert!(block.kind.is(kinds::TABLE));
    assert!(block.props.is_empty(), "the header row is the default");
    let t = table(&doc, id);
    assert_eq!((t.rows().len(), t.columns().len()), (3, 3));
    assert_eq!(t.filled(), 0);
    let first = CellKey::new(t.rows()[0], t.columns()[0].id);
    assert_eq!(s.selection, Selection::cell_caret(id, first, 0));

    // One undo step brings the paragraph back with what was typed.
    assert!(s.undo());
    let doc = s.doc();
    assert_eq!(doc.root(), [paragraph]);
    assert_eq!(doc.get(paragraph).unwrap().content.text(), "/tab");
}

#[test]
fn a_table_from_the_menu_takes_the_place_of_an_empty_heading() {
    // The menu replaces an otherwise empty block of any type, as it
    // does for a divider; `table_insert` replaces only a paragraph.
    let (mut s, heading) = table_from_menu("# /tab");
    let doc = s.doc();
    assert!(!doc.contains(heading));
    let id = doc.root()[0];
    assert!(doc.get(id).unwrap().kind.is(kinds::TABLE));
    assert_eq!(s.selection.table(), Some(id));
    assert!(s.undo());
    let doc = s.doc();
    assert_eq!(doc.root(), [heading]);
    let block = doc.get(heading).unwrap();
    assert!(block.kind.is(kinds::HEADING), "{:?}", block.kind);
    assert_eq!(block.content.text(), "/tab");
}

#[test]
fn a_table_from_the_menu_follows_a_block_with_text() {
    let (s, paragraph) = table_from_menu("Notes /table");
    let doc = s.doc();
    assert_eq!(doc.root().len(), 3);
    assert_eq!(doc.root()[0], paragraph);
    assert_eq!(doc.get(paragraph).unwrap().content.text(), "Notes ");
    let id = doc.root()[1];
    assert_eq!(s.selection.table(), Some(id));
    assert_eq!(table(&doc, id).rows().len(), 3);
}

#[test]
fn a_table_from_the_menu_is_saved_and_reopened() {
    let (mut s, _) = table_from_menu("/table");
    s.type_text("Name");
    let doc = s.doc();
    let id = doc.root()[0];
    let t = table(&doc, id);
    let first = CellKey::new(t.rows()[0], t.columns()[0].id);
    assert_eq!(t.cell(first).map(InlineText::text), Some("Name"));

    // Saved bytes.
    let bytes = s.store.export_snapshot().unwrap();
    // Opening reads no cell (B36); the cells are read before comparing.
    let mut reopened = Store::open(Arc::new(standard_registry()), 2, &bytes).unwrap();
    reopened.read_all();
    let reopened = reopened.snapshot();
    assert_eq!(reopened.root(), doc.root());
    assert_eq!(reopened.get(id), doc.get(id));
    assert_eq!(table(&reopened, id).cell(first).map(InlineText::text), Some("Name"));

    // Canonical JSON and Markdown, with the standard registry.
    let json = to_json_string(&doc);
    let back = from_json(&json, Arc::new(standard_registry()), Limits::default()).unwrap();
    assert_eq!(back.get(id), doc.get(id));
    let markdown = to_markdown(&doc);
    assert_eq!(markdown, "| Name |||\n| --- | --- | --- |\n||||\n||||\n");
    let read = from_markdown(&markdown, Arc::new(standard_registry()), &mut SeqIds::new(1));
    let read_table = table(&read, read.root()[0]);
    assert_eq!((read_table.rows().len(), read_table.columns().len()), (3, 3));
    assert_eq!(to_markdown(&read), markdown);
}

#[test]
fn a_pipe_table_reads_as_a_table_with_the_standard_set() {
    let doc = from_markdown(
        "| a | b |\n|---|--:|\n| 1 | 2 |\n",
        Arc::new(standard_registry()),
        &mut SeqIds::new(1),
    );
    let t = table(&doc, doc.root()[0]);
    assert_eq!((t.rows().len(), t.columns().len()), (2, 2));
    assert_eq!(t.columns()[1].align, Some(Align::Right));
}

#[test]
fn the_table_commands_run_under_their_standard_names() {
    let commands = Commands::default();
    assert!(commands.is_empty(), "no app command");
    for name in TABLE_COMMANDS {
        assert!(!name.contains('.'));
        assert_eq!(commands.get(name).map(|command| command.name()), Some(name));
    }
    let (mut s, _) = table_from_menu("/table");
    let doc = s.doc();
    let id = doc.root()[0];
    let args = PropValue::Map([("count".to_owned(), PropValue::Int(2))].into());
    let selection = s.selection.clone();
    let mut cx = CommandCx::new(&doc, &selection, None, s.store.ids());
    let tx = commands.run("table_insert_rows", &mut cx, &args);
    assert!(s.run(tx));
    assert_eq!(table(&s.doc(), id).rows().len(), 5);

    // Tab to a cell that is there only selects: a transaction with no
    // operation and the selection to show.
    let (doc, selection) = (s.doc(), s.selection.clone());
    let mut cx = CommandCx::new(&doc, &selection, None, s.store.ids());
    let tx = commands.run("table_next_cell", &mut cx, &PropValue::Null).unwrap();
    assert!(tx.ops.is_empty());
    let t = table(&doc, id);
    let second = CellKey::new(t.rows()[0], t.columns()[1].id);
    assert_eq!(tx.selection, Some(Selection::cell_caret(id, second, 0)));
}

/// An app's type that says it holds a table.
struct AppTable;

impl BlockSpec for AppTable {
    fn name(&self) -> &'static str {
        "acme.grid"
    }

    fn schema(&self) -> BlockSchema {
        BlockSchema::new("acme.grid", ContentKind::Table, ChildPolicy::None)
    }
}

#[test]
fn an_app_type_that_holds_a_table_is_refused() {
    let refused = Specs::with(vec![Box::new(AppTable)]).unwrap_err();
    assert_eq!(refused, RegisterError::Content("acme.grid".to_owned()));
    let mut registry = Registry::new();
    let schema = BlockSchema::new("acme.grid", ContentKind::Table, ChildPolicy::None);
    assert_eq!(registry.register(schema), Err(RegisterError::Content("acme.grid".to_owned())));
    assert!(!registry.is_known(&BlockKind::new("acme.grid")));
    // The standard name is taken by the standard set.
    let twice = BlockSchema::new(kinds::TABLE, ContentKind::Table, ChildPolicy::None);
    assert!(standard_registry().register(twice).is_err());
}

#[test]
fn a_pasted_pipe_table_goes_in_as_a_table_and_not_into_a_cell() {
    let mut s = Session::new(1);
    s.type_text("before");
    let registry = Arc::new(standard_registry());
    let fragment =
        from_markdown("| a | b |\n|---|---|\n| 1 | 2 |\n", registry, &mut SeqIds::new(50));
    let tx = cmd::insert_fragment(&s.doc(), &s.selection, &fragment, s.store.ids());
    assert!(s.run(tx));
    let doc = s.doc();
    let id = doc.root()[1];
    let t = table(&doc, id);
    assert_eq!((t.rows().len(), t.columns().len()), (2, 2));
    assert_ne!(id, fragment.root()[0], "a new block ID");

    // With the caret in a cell, pasting blocks changes nothing yet.
    let first = CellKey::new(t.rows()[0], t.columns()[0].id);
    let in_cell = Selection::cell_caret(id, first, 0);
    assert_eq!(cmd::insert_fragment(&doc, &in_cell, &fragment, s.store.ids()), None);
}
