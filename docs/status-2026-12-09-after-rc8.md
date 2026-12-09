# Status, 9 December 2026 (after release candidate 1.0.0-rc.8)

Entries of that day after 1.0.0-rc.8 and older than those in `status.md`, newest first. Earlier ones are in [`status-2026-12-09-rc8.md`](status-2026-12-09-rc8.md).

## 2026-12-09: declared blocks name the tunes they take

- A manifest's optional `tunes` field gives the declared type's tune policy: `"all"` (the default, as before), `"none"`, or a list of tune names, each a standard tune's or an app's, each once, at most 64 (`MOST_ONLY_TUNES`). A name need not be registered: the set registers its tunes. Refused: any other value, or a list that is not all names (`ManifestError::Field("tunes")`); a name that is not a tune's name, or one listed twice (the new `ManifestError::Tune`, naming it); more than 64 (`ManifestError::Limit`).
- `API_LEVEL` is 2: `tunes` is the first addition since level 1. The manifest format stays 1. A manifest of level 1 that gives `tunes` is refused, so one of level 1 reads the same on every editor; one without `tunes` reads at either level. A manifest declares no tunes of its own; an app registers them in code.
- The reader is split into `manifest/mod.rs` and `manifest/menu.rs`, its menu rows and kept strings, to stay under the size limit. The entries up to 1.0.0-rc.8 moved to `status-2026-12-09-rc8.md`.
- Specification: `docs/spec/manifest.md` gives the field, its faults, its limit and the decision on level and format, in place of the line that tunes were not yet in the format. `docs/extending-more.md` has a compiled example.
- Tests: `editor-blocks/tests/manifests.rs` (each form, each refusal, the limit itself and one past it, `tunes` at level 1, and a declared type with `["background"]` that takes only that tune through the registry's `takes_tune` and `tunes_of`); ten new fixtures in `corpus/fixtures/manifests`; `level-api.json` now names level 99.

## 2026-12-09: editor-qa takes editor-formats only for its tests

- `editor-qa`'s library (`tests/support`) does not use `editor-formats`; it is now a dev-dependency, used by the integration and scale tests only.

## 2026-12-09: the table block, step 4: tables in canonical JSON

- `editor-formats` writes a table as B40 gives it: a `table` block with `content: null` and its rows, columns and cells as the reserved property `$table`. Rows and columns are in order; a cell is written under its column's ID inside its row, in the form of inline content, only when its text is not empty; `width` and `align` only when set; keys sorted. Cells of removed rows and columns are not written. An atom attribute in a cell nested deeper than 32 levels is not written, so the property stays inside the 64 levels of a value.
- Reading lifts `$table` out of the properties into the table: the model's properties never hold it, and its bytes do not count toward the property limit. The read rules of B36 apply (an ID only as 32 hex digits, an ID listed again passed over with its entry, a setting that does not fit read as absent, a cell of no listed column ignored) and the limits of B35 (rows and columns past their limit left out with their cells; a cell past its text or mark limit left out; filled cells past the table's or the document's limit left out in document, row and column order; an atom attribute nested too deep left out alone). No `$table` that parses as JSON makes a document unreadable. A `table` with no `$table` is an empty table and its `content` is ignored; on any other type `$table` is a property like any other and is kept. The tagged Markdown fence reads a table the same way.
- A reader that knows no tables keeps a table as an unknown block and writes it back byte for byte: a block of a type the reader does not know that holds `$table` as stored and no text is written with `content: null`; a block of a known type keeps its empty text. Reading a table converts its other properties without `$table` and skips its ignored `content`. The nesting bound the reader puts on a document makes room for a table's levels around an atom attribute in a cell.
- Changed in the specification (B40, B42), where it did not say: the written form of an ID, rows listed again, two spellings of a column ID, the order cells are left out in, the writer's bound on atom attributes, and `content: null` for a kept table. Readers from before this change write such a block's `content` as an empty text, which a reader that knows tables ignores.
- The standard set has no table type yet (step 6); the tests use a registry of their own.
- Tests: `editor-formats/tests/tables` (the example of B40 written exactly; order, settings, removed rows and columns, empty cells, marks and atoms; read back unchanged; a reader without a table type writes it back byte for byte; damaged values: wrong types, bad and repeated IDs, bad settings, unreadable cells, deep values, deep atom attributes, and 1,500 seeded random damages; every limit of B35 on reading). `corpus/tables.json`, golden, read and written back unchanged with and without a table type; `corpus/tables-damaged.json` with its golden reading `tables-damaged.out.json`.

## 2026-12-09: undo of a removed block, pinned

- `editor-store` test `undo_removed_block.rs` pins what undo does to a removed block that another replica typed into: typing that arrived before the undo is taken back with the block on every replica, typing that arrives after it is kept, and replicas end the same. B5 states it as a known limit of 1.x, and `docs/integration.md` lists it among the known issues.
