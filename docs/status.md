# Status

Newest first.

## 2026-12-10: the table block, step 2c: cells read after opening

- Opening a document reads no table cell's text (B36, a decision now in `docs/spec/tables-read.md`, split out of `tables-view.md`). A table's rows, columns, settings and the keys of its cells are read at open; the cells of a row are read when it is asked for (`Store::read_rows`), when an edit touches it, or slice by slice (`Store::read_more(budget)`, whole rows, in document order), until `Store::pending` is false. `Store::read_table` and `Store::read_all` read one table or everything, for copying, finding and exporting whole tables; `Store::table_pending` and `Store::row_pending` say what is not read. A row not read shows no cells.
- Which cells read are held back past a cell limit is exact: a row not read can hold at most as many filled cells as cell objects, and when that could change the answer for a cell read, the rows before it are read first. An edit reads the rows whose cells it edits before the model checks it; one that fills a cell near a cell limit reads everything first, so the limit is refused exactly. Changes from another replica to a row not read are noted and come with the row's read. A full read keeps pending what was pending.
- Semantic change, accepted: until the background read finishes, a table's over-limit flag and which of its cells below the screen are held back are not yet known. Once every row is read, the snapshot, flags and counts are what a fresh load gives, as before.
- Cold opens to the first screen (`cargo run --release -p editor-store --example table_open`, which now reads the first 50 rows of the first table, then the rest): 50,000 filled cells in about 61 ms against 150 ms (was about 450 ms), 200,000 over four tables in about 241 ms against 1 s (was about 2.2 s); reading the rest takes about 0.36 s and 1.8 s. The limits stay as they were. The view still reads every cell after opening, in the background, until it reads the rows it shows.
- Tests: `editor-store/tests/tables/lazy.rs` (opening 50,000 cells looks at no cell object; a screen of rows reads those rows alone; bounded slices; rows read far down and in a later table held back exactly; rows that cannot reach a limit not read to count; cells filled elsewhere before a row read; remote keystrokes in rows not read; edits reading their rows; a first fill near the limit refused exactly; anchors in rows not read; a full read; a table removed and brought back). The seeded replicas now open with no cell read, also read rows and slices as steps, and are compared with a fresh load that reads everything; the other fresh-load checks compare likewise.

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

Earlier entries: [`status-2026-12-09-media.md`](status-2026-12-09-media.md), [`status-2026-12-09-tables.md`](status-2026-12-09-tables.md), [`status-2026-12-09-rc8.md`](status-2026-12-09-rc8.md), [`status-2026-12-09-rc7.md`](status-2026-12-09-rc7.md), [`status-2026-12-09-m4.md`](status-2026-12-09-m4.md), [`status-2026-12-09-rc6.md`](status-2026-12-09-rc6.md), [`status-2026-12-09-rc5.md`](status-2026-12-09-rc5.md), [`status-2026-12-09-rc4.md`](status-2026-12-09-rc4.md), [`status-2026-12-09-rc3.md`](status-2026-12-09-rc3.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-04.md`](status-2026-12-04.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).
