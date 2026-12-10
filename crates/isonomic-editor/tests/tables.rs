// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The table in the standard set, through the stable surface: its
//! commands run by name with `Command::Custom`, a move that only
//! selects, saving and opening, and an app's type that holds a table
//! refused.

extern crate ui as gpui;

use isonomic_editor::extend::*;
use isonomic_editor::model::{CellKey, Content, Document, Selection, Table, kinds};
use isonomic_editor::{Command, Editor, Options};
use ui::TestAppContext;

fn custom(name: &str, args: impl Into<PropValue>) -> Command {
    Command::Custom { name: name.to_owned(), args: CommandArgs::new(args) }
}

fn map(pairs: &[(&str, i64)]) -> PropValue {
    PropValue::Map(pairs.iter().map(|(k, v)| ((*k).to_owned(), PropValue::Int(*v))).collect())
}

fn editor(cx: &mut TestAppContext) -> Editor {
    cx.update(isonomic_editor::init);
    cx.update(|cx| Editor::from_markdown("", Options::new(1), cx))
}

fn the_table(doc: &Document) -> std::sync::Arc<Table> {
    let id = doc.root().iter().copied().find(|id| doc.get(*id).unwrap().kind.is(kinds::TABLE));
    match &doc.get(id.expect("a table")).unwrap().content {
        Content::Table(table) => table.clone(),
        other => panic!("not a table: {other:?}"),
    }
}

#[ui::test]
fn the_table_commands_run_by_name(cx: &mut TestAppContext) {
    let editor = editor(cx);
    let args = map(&[("rows", 2), ("columns", 3)]);
    assert!(cx.update(|cx| editor.run(custom("table_insert", args), cx)));
    let doc = cx.read(|cx| editor.document(cx));
    // The empty paragraph was replaced; normalization keeps a block of
    // text last.
    assert_eq!(doc.root().len(), 2, "{:?}", doc.root());
    let table = the_table(&doc);
    assert_eq!((table.rows().len(), table.columns().len()), (2, 3));
    let id = doc.root()[0];
    let first = CellKey::new(table.rows()[0], table.columns()[0].id);
    assert_eq!(cx.read(|cx| editor.selection(cx)), Selection::cell_caret(id, first, 0));

    // Rows below the caret's, one undo step.
    assert!(cx.update(|cx| editor.run(custom("table_insert_rows", map(&[("count", 2)])), cx)));
    assert_eq!(the_table(&cx.read(|cx| editor.document(cx))).rows().len(), 4);
    assert!(cx.update(|cx| editor.run(Command::Undo, cx)));
    assert_eq!(the_table(&cx.read(|cx| editor.document(cx))).rows().len(), 2);

    // Tab to the next cell only moves the selection: no change, no
    // undo step, and `run` says the document did not change.
    let version = cx.read(|cx| editor.version(cx));
    assert!(!cx.update(|cx| editor.run(custom("table_next_cell", PropValue::Null), cx)));
    let second = CellKey::new(table.rows()[0], table.columns()[1].id);
    assert_eq!(cx.read(|cx| editor.selection(cx)), Selection::cell_caret(id, second, 0));
    assert_eq!(cx.read(|cx| editor.version(cx)), version);

    // Tab in the last cell adds a row.
    let last = CellKey::new(table.rows()[1], table.columns()[2].id);
    cx.update(|cx| editor.select(Selection::cell_caret(id, last, 0), cx));
    assert!(cx.update(|cx| editor.run(custom("table_next_cell", PropValue::Null), cx)));
    assert_eq!(the_table(&cx.read(|cx| editor.document(cx))).rows().len(), 3);

    // Saved and opened again.
    let bytes = cx.read(|cx| editor.save(cx)).unwrap();
    let opened = cx.update(|cx| Editor::open(&bytes, Options::new(2), cx)).unwrap();
    let doc = cx.read(|cx| opened.document(cx));
    assert_eq!(doc.get(id), cx.read(|cx| editor.document(cx)).get(id));
}

#[ui::test]
fn a_table_command_outside_a_table_changes_nothing(cx: &mut TestAppContext) {
    let editor = editor(cx);
    for name in ["table_insert_rows", "table_next_cell", "table_clear"] {
        assert!(!cx.update(|cx| editor.run(custom(name, PropValue::Null), cx)), "{name}");
    }
    assert!(!cx.read(|cx| editor.can_undo(cx)));
}

/// An app's type that says it holds a table.
struct Grid;

impl BlockSpec for Grid {
    fn name(&self) -> &'static str {
        "acme.grid"
    }

    fn schema(&self) -> BlockSchema {
        BlockSchema::new("acme.grid", ContentKind::Table, ChildPolicy::None)
    }
}

/// Named as a table command, which no app's command may be.
struct Taken;

impl BlockCommand for Taken {
    fn name(&self) -> &str {
        "table_insert"
    }

    fn run(&self, _: &mut CommandCx<'_>, _: &PropValue) -> Option<Edit> {
        None
    }
}

#[test]
fn an_app_type_that_holds_a_table_is_refused() {
    assert_eq!(
        Extensions::new().block(Grid).build().err(),
        Some(ExtendError::Block(RegisterError::Content("acme.grid".into())))
    );
    assert_eq!(
        Extensions::new().command(Taken).build().err(),
        Some(ExtendError::Command(CommandError::Name("table_insert".into())))
    );
}

/// A table of `rows` by two columns as a pipe table, each cell holding
/// "cell row.column".
fn pipe_table(rows: usize) -> String {
    let mut out = String::from("| a | b |\n|---|---|\n");
    for row in 0..rows {
        out.push_str(&format!("| cell {row}.0 | cell {row}.1 |\n"));
    }
    out
}

#[ui::test]
fn exports_of_a_document_just_opened_hold_every_cell(cx: &mut TestAppContext) {
    // Opened from saved bytes, the editor reads no cell: it reads the
    // rows it draws, and the rest in the background. Every export holds
    // every cell all the same, also before that read is done.
    cx.update(isonomic_editor::init);
    let made = cx.update(|cx| Editor::from_markdown(&pipe_table(3_000), Options::new(1), cx));
    let bytes = cx.read(|cx| made.save(cx)).unwrap();
    let editor = cx.update(|cx| Editor::open(&bytes, Options::new(2), cx)).unwrap();
    let last = "cell 2999.1";
    let doc = cx.read(|cx| editor.document(cx));
    assert_eq!(the_table(&doc).filled(), 2 * 3_000 + 2);
    assert!(cx.read(|cx| editor.markdown(cx)).contains(last));
    assert!(cx.read(|cx| editor.readable_markdown(cx)).contains(last));
    assert!(cx.read(|cx| editor.html(cx)).contains(last));
    assert!(cx.read(|cx| editor.plain_text(cx)).contains(last));
    assert!(cx.read(|cx| editor.json(cx)).contains(last));
    let saved = cx.read(|cx| editor.save(cx)).unwrap();
    let reopened = cx.update(|cx| Editor::open(&saved, Options::new(3), cx)).unwrap();
    assert!(cx.read(|cx| reopened.markdown(cx)).contains(last));
}
