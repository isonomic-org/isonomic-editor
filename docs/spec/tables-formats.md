# Isonomic Editor: Tables, part 3: formats, paste, compatibility, crates and build plan

Continues [part 1](tables.md) (B32 to B35) and [part 2](tables-view.md) (B36 to B39).

## B40. Formats

**Canonical JSON.** The format stays `isonomic.doc/1` and a block keeps its six keys. A table is written with `content: null`, no children, and its rows, columns and cells as one reserved property, `$table` (keys that start with `$` are the editor's, B23):

```json
{
  "id": "000000000000000a0000000000000007",
  "type": "table",
  "props": {
    "$table": {
      "columns": [
        { "id": "000000000000000a0000000000000008" },
        { "align": "right", "id": "000000000000000a0000000000000009", "width": 12.5 }
      ],
      "rows": [
        { "cells": { "000000000000000a0000000000000008": { "text": "Name" },
                     "000000000000000a0000000000000009": { "text": "Total" } },
          "id": "000000000000000a000000000000000a" },
        { "cells": {}, "id": "000000000000000a000000000000000b" }
      ]
    },
    "header_row": true
  },
  "tunes": {},
  "content": null,
  "children": []
}
```

- **Why a property.** A reader of 1.0 to 1.x that knows no tables keeps a block's type name and its properties as stored, including keys it does not know, and writes them back unchanged (B23, B25). So such a reader keeps a table as an unknown block and loses nothing of it. A seventh key on the block would be dropped by those readers, and a new shape of `content` is one they would misread.
- **Writing.** Rows and columns are in order. A cell is written under its column's ID inside its row, in the form of any inline content (`text`, `marks`, `atoms`), and only when its text is not empty. `width` and `align` are written only when set. Keys are sorted, so the output is deterministic. Cells of removed rows and columns are not written. A block that holds `$table` as a stored property and has no text, which is how a reader that knows no tables keeps a table, is written with `content: null` too, so that such a reader writes a table back byte for byte.
- **Reading.** The reader lifts `$table` out of the properties into `Content::Table`; the model's `props` never hold it. It applies the read rules of B36 and the limits of B35 and never fails for what is inside `$table`: an entry it cannot read is passed over. An ID is read only in its written form, exactly 32 hex digits; a row or column listed again is passed over with what its entry holds; a cell named under two spellings of one column ID counts once, the first in key order. Rows past the row limit and columns past the column limit are left out with their cells; a cell past the text or mark limit of a cell is left out, and filled cells past the table's or the document's cell limit are left out counted in document, then row, then column order (B35). Whatever `content` a `table` block carries is ignored. A `table` with no `$table` is an empty table. On any other type, `$table` is an unknown property like any other and is kept.
- **Nesting.** `$table` nests at most 8 levels around an atom attribute, and such an attribute at most 32 (B35), so the whole value is inside the 64 levels every 1.x reader takes for a property value (B19). The writer leaves out an atom attribute in a cell nested deeper than 32 levels; the reader leaves out one nested deeper than the cell limit, the atom and its cell kept. The reader's bound on the nesting of a whole document makes room for a table's 9 levels inside a block around such an attribute, whatever the limit on property values.
- **The typed clipboard payload** is canonical JSON, so it carries tables the same way.

**Markdown.** Pipe tables, both ways.

```markdown
| Name | Total |
| :--- | ---: |
| Pears \| apples | **12** |
```

- **Writing.** A row is a line that starts and ends with a pipe, cells between pipes with one space each side. The second line is the delimiter row: `---`, `:---`, `:---:` or `---:` per column for no, left, center or right alignment. A cell is written as inline Markdown (B12), with a pipe in its text written `\|`, in code spans too, and an empty cell as nothing between its pipes. The table is indented to its depth like any block.
- **What fits.** A pipe table always has a header row and holds one line per row. In the lossless mode (B25) a table *fits* when its pipe form reads back as the same table but for its IDs, which are not written, as a paragraph's ID is not. The writer first checks what can never fit (`header_row` false, `header_column` true, no row or no column, a column with a width, a cell with a line break), then writes the pipe form, reads it and compares; so a cell whose text starts or ends with a space, which the pipe form would lose, does not fit. A table that does not fit is written as the tagged fence `` ```isonomic:table `` holding its canonical JSON, which loses nothing. In the readable mode every table is a pipe table: the first row is the header whatever `header_row` says, a line break in a cell is written `<br>`, widths and the header column are dropped, and an empty table is written as nothing.
- **Reading.** A table starts at a line that holds at least one unescaped pipe and is followed by a delimiter row with the same number of cells; it runs to the first line that is blank or holds no pipe. The outer pipes may be missing. `\|` is a pipe in a cell's text; `<br>` in a cell is a line break. A row with fewer cells than the header leaves the rest empty. A row with more keeps the excess, pipes included, as text at the end of its last cell, so nothing is dropped. The result has `header_row` true and new IDs. A table past the row or column limit, or whose cells would take it or the document past a cell limit, is read as a code block holding its lines (B35); lines past the text limit of a block go on in a further code block, split at a line end, so none is cut. Lines with pipes and no delimiter row stay paragraphs.
- **Round trip.** Reading what the lossless writer wrote gives the same table but for its IDs; the fixtures of `corpus/fixtures/markdown-in` and `markdown-out` pin each case.

**HTML export.** `<table>`, with a `<colgroup>` of one `<col>` per column, carrying a `style` width in `rem` when the column has one. The header row is a `<thead>` of `<th scope="col">`, the other rows a `<tbody>`; with `header_column` the first cell of each body row is `<th scope="row">`. Alignment is `style="text-align: …"` on each cell of the column. Cells hold inline HTML as a paragraph does, line breaks as `<br>`. The allow-list (B25) admits these elements, `scope`, and those two style properties with values the writer itself formats. An empty table writes nothing.

**Plain text.** One line per row, cells joined by tabs; a tab or line break inside a cell is written as a space. This is also what pastes into a grid of another application.

## B41. Copy and paste

**Copy and cut.**

- A table inside a block or text selection is copied whole, like any block.
- A `Cells` selection is copied as a table of its own, holding the selected rows and columns in table order with their cells, column settings and IDs; `header_row` is kept only when the first row is among them, and `header_column` likewise. The clipboard text is that table in readable Markdown, with the typed payload attached (B10).
- A `CellText` selection copies text, as in a paragraph.
- Cut copies, then clears the cells (one undo step). It removes no row or column.
- A copy whose typed payload would pass the paste size limit (16 MiB, B19) puts the text alone on the clipboard, since no editor would read the payload back.

**Paste with the caret or a selection in a table.**

| What is pasted | Goes in as |
|---|---|
| One table (typed payload, or Markdown that reads as one table and nothing else) | Cell by cell, from the caret's cell or the top-left selected cell, right and down, replacing those cells' text. Rows and columns are added at the end where the pasted table is larger. Settings and headers of the pasted table are not applied |
| Plain text holding a tab | A grid: lines are rows, tabs split cells. Pasted like a table |
| One text block | Text at the caret, or in place of the selected text. With `Cells` selected: into the anchor cell, replacing its text |
| Anything else | The text of the pasted blocks, in document order, joined by line breaks, at the caret. A cell holds text, never blocks |

Rows and columns a paste adds to a table get fresh IDs; only a whole table pasted as a block of its own keeps its IDs, since it is a new block with cells of its own.

Paste as plain text puts the text in the cell as written. A paste that would pass a limit of B35 is refused whole and changes nothing. Each paste is one undo step; the selection ends as `Cells` over what was pasted, or as the caret after pasted text.

**Paste outside a table.**

- A typed payload with a table goes in as a block, with a new block ID.
- Pasted text is read as Markdown (B10), so a pipe table becomes a table block.
- Text with tabs stays text outside a table.
- **HTML** waits on the clipboard request R5, like all HTML paste. The mapping, for then: a `<table>` becomes a table; `<th>` cells in its first row set `header_row`; a cell that spans puts its text in its top-left cell and leaves the others empty; a table inside a cell is read as its plain text; column widths and styles are not read.
- **Duplicate** of a table block copies rows, columns, settings and cells, with a new block ID.

## B42. Compatibility

**Saved bytes and updates.** No format changes. A table adds keys to a block's own map (B33) that earlier versions do not read. Because every writer changes only the keys it knows, a 1.0 to 1.x editor that knows no tables:

- loads and merges documents and updates with tables, and keeps every table whole in its replica;
- shows a table as an unknown block named `table` (1.0 itself shows an empty line of text; typing there changes the block's own text object, which a table does not read);
- can move and delete the block, and undo both. Its *duplicate* and *paste* build a new block from what it read, so the copy has no rows: a later version shows it as an empty table;
- sends updates a table-aware replica merges with no loss. A table it deleted and brought back by undo, while another replica typed into a cell, shows that text when the typing reaches it after the undo: the block's objects come back with the block, and the cell is read by its key (B33). Typing that reached it before the undo is taken back with the block, as text typed into any block it removed and brought back is; every replica ends the same.

**Canonical JSON and Markdown.** An earlier reader keeps a table as an unknown block with its `$table` property, and writes it back as it read it, but for one key: readers from before the table's canonical JSON write the block's `content` as an empty text instead of `null`, which a reader that knows tables ignores, so nothing of the table is lost. Readers from then on write it back byte for byte. The tagged fence carries the same JSON. Two bounds are the earlier reader's own. It holds a block's properties to 1 MiB, so it leaves out a table whose `$table` is larger, as it leaves out any block past a limit: with the IDs and keys written around each cell that is a table of about 10,000 filled cells of a few words. Saved bytes and updates have no such bound. This goes into the known issues of `docs/integration.md` with step 13. And it reads a pipe table as paragraphs of text.

**A table that came through an earlier reader.** When an earlier version reads canonical JSON into a live document, the table becomes a block of type `table` with a stored `$table` property and no lists. A table-aware replica that merges it reads it as an unknown block (B36, rule 6): kept whole, moved, copied and deleted, not edited. Writing that document as canonical JSON gives the form above again, since properties are written as stored, and reading that gives a working table. Turning such a block into a live table in place is not in M3.

**The crate.** Tables come in a minor version of 1.x. That holds only if step 0 of B44 is in 1.0.0: marking `Content` and `Selection` `#[non_exhaustive]` and widening the IDs are breaking changes after it. Added to the stable surface: the model types of B32, `Content::Table`, `Selection::CellText`, the table methods of `Edit`, the commands of B39. `Selection::Cells` keeps its shape. Anchor bytes of version 1 are unchanged; version 2 is new (B33). An app that matches `Content` or `Selection` needs a wildcard arm, as `docs/api.md` asks.

**Not in M3.** Merged cells; blocks inside a cell; a pinned header row or column; sorting, filtering, formulas and column types (that is the grid, B18); a table as an app's own block type; turning other blocks into a table or back; HTML paste.

## B43. Crates

| Piece | Crate | Why there |
|---|---|---|
| `RowId`, `ColumnId`, `CellKey`, `Table`, `Column`, `Align`, `Content::Table`, `ContentKind::Table`, `TableDraft`, the ten operations, their checks, the limits of B35, the read rules of B36, `Selection::CellText`, `Changes::cells` and `rows` | `editor-model` | Plain data and pure checks, used by everything |
| The replicated form of B33: mergeable lists, cell map and cell texts, reading and re-reading, held-back cells, cell anchors and anchor bytes version 2 | `editor-store` | The only crate that names the replication library |
| The commands of B39, text commands over a cell, the key moves of B37, copy and paste of cells, find and replace in cells, the table methods of `Edit` | `editor-commands` | Pure functions to transactions |
| `$table` in canonical JSON, pipe tables in and out, the fit rule, HTML and plain text | `editor-formats` | Text in and out; no view |
| `TableSpec`, its insert-menu row and forms, the commands registered in the standard set | `editor-blocks` | Where the standard specs live |
| Table rows in the row index, cell leaves, the column window, sideways scroll, grips, bars, menus, drags, cell selection painting, input in cells | `editor-gpui` | It draws |
| Re-exports; `Command::Custom` already runs the commands | `isonomic-editor` | The stable surface |
| Convergence and scale tests | `editor-qa` | Across the headless crates |

Every headless crate stays headless and builds for WebAssembly: a server or an agent reads, edits and converts tables with no view linked. The grid engine is not involved (rule 14).

## B44. Build plan

Small pull requests, in order; each has its tests and leaves the editor working.

| | Change | Tested by |
|---|---|---|
| 0 | **In 1.0.0,** a change of its own: `Content` and `Selection` marked `#[non_exhaustive]`; `RowId` and `ColumnId` widened to 128 bits | The matches on both enums outside `editor-model` gain wildcard arms (an unknown `Content` reads as no text, an unknown `Selection` selects nothing); a changelog line |
| 1 | Model: the types of B32, `Content::Table`, `TableDraft` and `BlockDraft::table`, the operations of B34 on `Document`, limits for edits made here, `Changes`. Every wildcard arm step 0 put on a match of `Content` is gone over: a table gets its own arm wherever no text is the wrong answer | Unit tests per operation and per refusal; property test: random table operations never panic and every result passes the invariants |
| 2a | Store: the replicated form, every table object mergeable, reading and partial re-reading, undo, entries made in a commit undo passes over (written after the model and the store's limit checks accept the edit, and before `apply_steps` takes the version it rolls back to; an edit that is refused makes no entry), the unknown-block reading of a stored `$table` (B36, rule 6) | Convergence fuzzing with two and three replicas over all table operations, updates exchanged in random order, ending identical with no repair, including "removed on both, undone on both, removed again"; the same empty cell filled on two replicas, one undoes, the other's text stays; a plain value, a plain object and a mergeable object of another kind at a cell key; a cell's first edit refused part way leaves the earlier undo step in place; a table deleted and brought back by undo while another replica typed into a cell shows that text when it arrives after the undo, also when the delete and undo are made in the store of 1.0.0-rc.1, and typing that arrived before is taken back on every replica alike; an undone row removal keeps text typed elsewhere; an update with cells is taken in by the store of 1.0.0-rc.1 and comes out of it unchanged; saved bytes per cell measured |
| 2b | Store: limits on load and remote update (left out, held back, flagged), running cell counts, and the refusal of a cell's first edit at 200,000 cell objects, made by the store before anything is written (the model does not see cells of removed rows and columns) | A load over each limit, and room made again; a remote clear in one table releases a held-back cell in another; two replicas each make a cell's first edit at 199,999 cell objects and the table stays in the document, flagged, and takes no further cell; cold opens at 50,000 and 200,000 filled cells measured against the budgets of B35 |
| 3 | Cell anchors and anchor bytes version 2 | An anchor follows edits in its cell and moves of its row; version 1 bytes unchanged; damaged and foreign bytes give `None` |
| 4 | Canonical JSON: `$table` written and read | Golden files in `corpus/`; a fixture read with a registry that has no table type and written back byte for byte; damaged `$table` values read without error |
| 5 | Commands: `Selection::CellText`, the table methods of `Edit`, text commands over a cell, the commands of B39, the key moves of B37. The wildcard arms on matches of `Selection` are gone over as those on `Content` were | A test per command and per refusal; property test: random command sequences in and around tables keep the invariants; undo steps counted per case |
| 6 | `TableSpec` joins the standard set: the `table` schema, the insert-menu row, the commands. Until step 8 the view draws a table as an unknown block | A table inserted from the menu, saved and reopened; a command run through `Command::Custom`; an app's type that declares table content is refused |
| 7 | Markdown in and out, the fit rule, readable mode; HTML export; plain text | Fixtures in `corpus/fixtures/markdown-in`, `markdown-out` and `html-out`: escapes, alignment, short and long rows, nesting under a list item, each case that falls back to the fence (leading and trailing spaces in a cell among them), tables past a limit, a fallback longer than one block's text |
| 8 | View: table rows in the row index, cells as leaves, caret, typing, input methods, Tab, Enter and arrows | Headless view tests; counter tests: one leaf per keystroke and no rows listed in a 10,000-row table; a composition in a cell is one undo step |
| 9 | View: cell selection by drag and by Shift with arrows, islands, Escape, clearing, marks over cells | View tests for each row of the key tables; a selection that survives a remote row move and a remote row removal |
| 10 | View: column widths, the column window, sideways scroll, row heights | Counter tests at 10,000 by 200 for the budgets of B38; a scale test in `editor-qa` opens, edits and saves such a table at the cell limit |
| 11 | View: grips, add bars, menus, row and column drags, border drags, header switches, held-back cells | An end-to-end scenario per menu row and per drag; undo steps counted; stories and screenshots, light and dark |
| 12 | Copy, cut and paste of cells and tables; the paste table of B41 | Fixtures in `corpus/fixtures/paste`; a paste past each limit changes nothing |
| 13 | Find and replace in cells; roles for assistive technology; `docs/FEATURES.md`, `docs/api.md`, `docs/keys.md`, the known issue of B42 in `docs/integration.md` | Find steps through cells in row order and replaces in one transaction; role tests; the doc tests |

Step 0 changes what an app compiles against and comes first, alone. Steps 1 to 4 are headless. Steps 1 to 5 test with a registry of their own that holds the `table` schema; the standard set has no table before step 6, so no document gets one from the insert menu or a paste before then. Step 7 depends only on step 4, and step 12 on steps 7 and 9. M3's exit criterion for tables (B21) is met by the tests of steps 2a, 7 and 11.
