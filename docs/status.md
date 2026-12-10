# Status

Newest first.

## 2026-12-10: the table block, step 6: the table in the standard set

- `editor-blocks` gives the table's spec (`table.rs`): the schema of B32 (`ContentKind::Table`, no children, `header_row` default true and `header_column` default false, the background tune only) and one insert menu row, Table, before Table of contents. `editor_blocks::table::{HEADER_ROW, HEADER_COLUMN}` name the switches; `kinds::TABLE` names the type. Its formats are the editor's own (B40). Until step 8 the view draws a table as an unknown block.
- The insert menu makes a table as a new block (`editor_commands::MENU_TABLE`, three by three) with its rows, columns and cells in the same operation, the caret in its first cell. It takes the place of the block the menu was typed in when that block is otherwise empty (that block is removed, its ID with it), else it goes after it; normalization keeps a paragraph after a table that ends the document. One undo step gives the block back with what was typed.
- The table's commands are in every editor's command set under their names of B39: `Commands::get` looks up the app's command, then the standard one. Standard names have no dot and an app's always have one, so neither hides the other; an app command named as a standard one is still refused.
- `Command::Custom` applies an edit that only selects (Tab to a cell that is there): the selection moves, the document does not change and no undo step is made. `Editor::run` returns `false` for it, as it says for a command that only moves the selection; `BlockHandle::run` returns `true`.
- `Registry::register` refuses an app's type that declares table content, as the new `RegisterError::Content`; `Specs::with` and `Extensions::build` go through it.
- With the table in the standard set, a pipe table in loaded or pasted Markdown is read as a table, and a pasted table goes in as a block with a new ID. No golden file changed: the corpus already read tables with a registry of its own, now the standard one. Tests that added their own `table` type now use the standard registry; those that check a reader without tables build the standard set without its table.
- Specification: B26 says what `Command::Custom` does with an edit that only selects and where the standard commands live; B32 names the refusal; B37 and B39 say how the menu inserts a table and drop the line that `Command::Custom` does not apply a move.
- Tests: `editor-blocks/tests/table_block.rs` (the schema; a table from the menu in place of an empty paragraph or an empty heading and after a block with text, undone in one step; saved bytes, canonical JSON and Markdown read back; a pipe table read and pasted; the commands under their standard names; an app's type refused), `isonomic-editor/tests/tables.rs` (commands through `Command::Custom`, a Tab that only selects, a Tab that adds a row, saved and opened; nothing changed outside a table; an app's table type and a command named `table_insert` refused).

## 2026-12-10: cell anchors, follow-ups

- View tests for a selection in a table cell: a local edit that says nothing of the selection carries it along (typing before it or right at its end, edits in another cell, a row put in above, text taken out before it); undo puts back the selection from before the step and redo keeps it in its cell; a held-back cell coming in after another replica makes room leaves a selection in another cell where it was (`editor-gpui/tests/cell_selection.rs`).
- `docs/spec/model.md` describes anchor bytes version 2 next to version 1, and names the versions a decoder reads. The capacity of an encoded anchor is named after the longest header instead of a bare number.

## 2026-12-10: the table block, step 3: cell anchors

- An anchor may be in a table cell's text: `Store::cell_anchor(table, cell, offset, affinity)` takes one and `Store::resolve_cell` gives where it is now as a `CellPosition` (new in `editor-store`), always on a grapheme boundary of the cell's text. It follows edits in its cell, local and remote, and moves of its row and column; while its row or column is out of its list, or the cell is held back, it resolves to `None`, and again once the row is back (undo, or a merge). `Anchor::cell` tells a cell anchor from one in a block's text; `Store::resolve` gives `None` for a cell anchor.
- `Anchor::encode` writes a cell anchor as version 2 (B33): version byte `2`, the table's block ID, the row ID, the column ID, then the fields of version 1 from the affinity on. Anchors in a block's own text are written as version 1, byte for byte as before. Damaged, truncated, foreign and unknown-version bytes give `None`.
- The view holds a text selection in a cell by two cell anchors, so another replica's typing in the cell and moves of its row carry it along; when its row goes, it moves to a cell that is left, as before.
- Tests: `editor-store/tests/cell_anchors.rs` (edits in the cell and elsewhere, row and column moves, removal and undo of a row, a column and the table, text typed elsewhere in a removed row, grapheme joins, where an anchor can be taken, held-back cells), `cell_anchor_bytes.rs` (the layout of version 2, two replicas exchanging an anchor, a marker not yet received, foreign, damaged and unknown bytes), `anchor_bytes.rs` (version 1 golden bytes) and `editor-gpui/tests/cell_selection.rs` (a selection in a cell through a merge).

## 2026-12-10: dates, notes

- The 3,000 seeded texts also run around two dates side by side, at most two dates read back and Markdown written twice the same; the test says why text against a date's letters or digits is left out (a documented limit).
- `docs/integration.md`: with or without a host, `@` opens the menu at once with dates, so Enter before the host answers puts in the first one, today. A comment in the mention search says the menu's own dates take the `date` kind's place, which the standard kinds always hold.

## 2026-12-10: an undo or a redo that never returns, logged

- BUG-20 in `docs/qa/bugs.md`: after seeded runs of table edits, an undo (seed 2949, step 126) or a redo (seed 12972, step 139) on the second replica never returns; the call that spins is the replication library's undo or redo of one commit. `editor-store/tests/tables/history_hang.rs` replays both, ignored (`BUG-20`), each in a thread that fails after 120 s instead of hanging. Not fixed.

## 2026-12-10: dates, follow-ups

- Two dates side by side round-trip through Markdown: a date right after another one is read as a date, though its `@` follows a digit. The 3,000 seeded texts now also check that Markdown written, read and written again is the same.
- The mention menu's own dates are shown at once, before the host answers: a host whose searches never end still offers Today, Tomorrow and Yesterday. A host's date with the ID of one of the menu's own is shown once, and a hit the person moved to stays chosen when the host's hits come in.
- `docs/integration.md`: give the person's calendar (the default is the UTC day), and without a host `@` then Enter now puts in today's date.
- Tests: `editor-formats/tests/dates.rs` (dates side by side; written twice the same), `editor-gpui/tests/date_page_links.rs` (dates before the host answers, a host that never answers, the host's same day shown once, a moved selection kept), `mentions.rs` updated for the dates shown at once.

Earlier entries: [`status-2026-12-09-late.md`](status-2026-12-09-late.md), [`status-2026-12-09-tables.md`](status-2026-12-09-tables.md), [`status-2026-12-09-rc8.md`](status-2026-12-09-rc8.md), [`status-2026-12-09-rc7.md`](status-2026-12-09-rc7.md), [`status-2026-12-09-m4.md`](status-2026-12-09-m4.md), [`status-2026-12-09-rc6.md`](status-2026-12-09-rc6.md), [`status-2026-12-09-rc5.md`](status-2026-12-09-rc5.md), [`status-2026-12-09-rc4.md`](status-2026-12-09-rc4.md), [`status-2026-12-09-rc3.md`](status-2026-12-09-rc3.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-04.md`](status-2026-12-04.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).
