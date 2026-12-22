# Embedding the editor, part 2

Continues [the guide](api.md). Every code block here is compiled as a test too (`cargo test -p isonomic-editor --doc`).

## Tables

A table is a block of the standard type `table`: an ordered list of rows, an ordered list of columns with their settings (a width, an alignment), and the text of its cells, each keyed by its row's and its column's IDs. Rows and columns are not blocks, and a cell holds one inline text. People insert one from the insert menu, and a pipe table in Markdown read or pasted becomes one. `block.content.table()` gives a table block's `model::Table`; `rows`, `columns` and `cell` read it, and `filled_cells` gives the cells with text, row by row and then column by column. An empty cell has no text.

```rust
use isonomic_editor::model::{Document, Table};

/// Each row of the first table, its cells' text joined by tabs.
fn first_table_as_lines(doc: &Document) -> Vec<String> {
    let Some(table) = doc.flat().into_iter().find_map(|id| doc.get(id)?.content.table()) else {
        return Vec::new();
    };
    let cell = |table: &Table, row, column| {
        let key = isonomic_editor::model::CellKey::new(row, column);
        table.cell(key).map_or(String::new(), |text| text.text().to_owned())
    };
    let row_text = |row| {
        let cells = table.columns().iter().map(|column| cell(table, row, column.id));
        cells.collect::<Vec<_>>().join("\t")
    };
    table.rows().iter().map(|row| row_text(*row)).collect()
}
# fn main() {}
```

A caret or a range in a cell is `Selection::CellText`, with offsets in the cell's text; whole cells are `Selection::Cells`, every cell where a listed row crosses a listed column. A text selection never leaves its cell. Tab, Enter and the arrows move from cell to cell, and in and out of the table (`docs/keys.md`). A person selects cells by a drag, Shift-click or Shift with an arrow, so an app hears `Selection::Cells` in `Change::Selection`; copy and cut give selected cells as a table of their own, and a paste with the caret or cells in a table goes in cell by cell. Find looks in cells too, row by row, and replaces in them; every replacement of a replace-all, in blocks and cells alike, is one undo step.

The table's commands are in every editor's command set and run by name with `Command::Custom`, on the selection's table: `table_insert`, `table_insert_rows`, `table_insert_columns`, `table_remove_rows`, `table_remove_columns`, `table_move_rows`, `table_move_columns`, `table_duplicate_rows`, `table_duplicate_columns`, `table_clear`, `table_set_column`, `table_next_cell`, `table_previous_cell` and `table_cell_below`. Their arguments are one map; a command given no `rows` or `columns` acts on those of the selection.

```rust
use std::collections::BTreeMap;

use isonomic_editor::extend::{CommandArgs, PropValue};
use isonomic_editor::ui::App;
use isonomic_editor::{Command, Editor};

/// Inserts a table of `rows` by `columns`, with a header row, after
/// the caret's block.
fn insert_table(editor: &Editor, rows: i64, columns: i64, cx: &mut App) -> bool {
    let mut args = BTreeMap::new();
    args.insert("rows".to_owned(), PropValue::Int(rows));
    args.insert("columns".to_owned(), PropValue::Int(columns));
    args.insert("header_row".to_owned(), PropValue::Bool(true));
    let args = CommandArgs::new(PropValue::Map(args));
    editor.run(Command::Custom { name: "table_insert".into(), args }, cx)
}

/// Adds a row under the selected ones.
fn add_row_below(editor: &Editor, cx: &mut App) -> bool {
    let mut args = BTreeMap::new();
    args.insert("side".to_owned(), PropValue::from("after"));
    let args = CommandArgs::new(PropValue::Map(args));
    editor.run(Command::Custom { name: "table_insert_rows".into(), args }, cx)
}
# fn main() {}
```

An app's own commands edit tables through the table methods of `Edit` (`insert_table`, `insert_row`, `remove_row`, `move_row`, `insert_column`, `remove_column`, `move_column`, `set_column`, `replace_cell_text`, `add_cell_mark`, `remove_cell_mark`). Opening a document reads no cell: rows are read as they are drawn and in the background. `Editor::document(cx)` and every export always hold every cell; a host callback that looks at the document while rows are still being read may see such a row as empty cells. To assistive technology each row of a table is a table of the whole table's size holding one row with its place, and each cell a cell, or a column or row header in a header row or column, named by its text.

## Errors and limits

Every fallible call returns `Result<_, isonomic_editor::Error>`, and nothing changes when it fails: `Error::Open` for bytes that are not a saved document, `Error::Save` when the document cannot be written out, and `Error::Update` for bytes that are not updates or a version, and `Error::Edit` for an agent's edit that does not fit the document. No input panics: documents, pastes and updates from other people are held to the editor's limits (blocks per document, text per block, nesting depth and others), and one that goes past a limit is cut down or refused rather than crashing the app.

## An app's own block types

An app adds block types of its own, and gives the editor a host for what needs the outside, through `isonomic_editor::extend` and `isonomic_editor::host`. The guide, with compiled examples, is [`extending.md`](extending.md) and [its second part](extending-more.md). In short: implement `extend::BlockSpec` for each type (a name `namespace.name`, a schema, insert menu rows), and `extend::BlockView` to draw it; register commands, keys, typed prefixes, tunes and declared blocks; check the set once with `Extensions::new()...build()`, which names the first fault; give it to every editor with `Options::extensions`. A view never changes the document itself: its event handlers keep a `BlockHandle` and edit through it, one undo step per edit (or grouped, or settled with no step). Every call into app code is guarded: a panic or a slow view costs the view, never the data, and is reported by `Editor::faults` and `Change::Faulted`. With `ExtensionsBuilder::host`, links, images, files, mentions and link previews go through the app's `host::Host`, whose every method denies by default.

## What is stable

From 1.0, everything this crate names keeps working across minor versions: `Editor` and its methods, `Options`, `Mode`, `Change`, `Command`, `Mark`, `Version`, `Error`, the `theme` module, the `model` types, `init`, and the `extend`, `host` and (since 1.1) `live` modules. Enums, `Options` and the structs of `extend` and `host` are `#[non_exhaustive]`: new cases and fields may come in a minor version, so match with a wildcard arm and build values with their constructors and setters (`Options::new`, `BlockSchema::new`, `PropDef::new`, `MenuEntry::new`, `TuneDef::new`, `Stored::new`, `MentionHit::new`, ...). Traits (`BlockSpec`, `BlockView`, `BlockCommand`, `Forms`, `Host`) gain only methods with defaults. `BlockCx`, `CommandCx` and `BlockRef` are opaque and read through their methods. Saved bytes and updates from 1.0 stay readable by later 1.x versions.

The stable names of `extend`: `Extensions`, `ExtensionsBuilder`, `ExtendError`, `RegisterError`, `CommandError`, `KeyError`, `ManifestError`, `BlockSpec`, `BlockSchema`, `BlockKind`, `ContentKind`, `ChildPolicy`, `TunePolicy`, `Enter`, `PropDef`, `PropType`, `PropRule`, `PropValue`, `Props`, `TuneDef`, `TuneChoice`, `MenuEntry` (with `BASIC_GROUP`, `ADVANCED_GROUP`, `MEDIA_GROUP` and `OTHER_GROUP`), `InputRule`, `Forms`, `sanitize_html`, `BlockRef`, `BlockView`, `BlockCx`, `BlockSelection`, `BlockHandle`, `MenuItem`, `Frame`, `Preset`, `BlockCommand`, `CommandCx`, `CommandArgs`, `Edit`, `Fault`, `FaultKind`, `Clock`, `SystemClock`, `ManualClock`, `Calendar`, `SystemCalendar`, `FixedCalendar`, `DeclaredSpec`, `read_manifest`, `API_LEVEL`, `MANIFEST_FORMAT`, and the limits named `MOST_*`, `RENDER_BUDGET`, `RENDER_STRIKE` and `STRIKES_TO_SUSPEND`. Of `host`: `Host`, `Hosted` (the editor's opaque handle on the host, as `BlockCx::host` gives it), `HostFuture`, `deny`, `none`, `HostError`, `ImageLoad`, `Incoming`, `Source`, `Stored`, `Progress`, `Pick`, `LinkPreview`, `MentionHit`. With them, `Command::Custom`, `Change::Faulted`, the marks an `Edit` adds or removes, `model::TextMark` and `model::MarkKind`, what its table methods take, `model::TableDraft` and `model::ColumnSetting`, and the reader of rich text, `model::RichText`, `model::Span` and `model::InlineAtom`, and `model::Date`. Items marked `#[doc(hidden)]` are not covered: they are the crates' own plumbing (such as `Document::apply`, `InlineText::from_runs`, `CommandCx::new`, `BlockRef::new`) and may change in any release. A test names each one (`crates/isonomic-editor/tests/stable_names.rs`).

Not in 1.0, and planned: opening a long document in the background without holding up the first frame, which the crates underneath already do and this crate does not yet offer; and the agent tools as calls from outside the app. The view crate's other public items (its state, its view and their methods) are not covered and may change.
