# Changelog

Newest first. Versions follow semantic versioning from 1.0.0; the stable surface is what the `isonomic-editor` crate names (see `docs/api.md`).

## Unreleased

### Added

- `bidi-direction`, a feature that is off by default, sets text without letters in its block's direction. It needs the framework patch in the app's workspace (`docs/integration.md`).
- Keyboard shortcuts open the row and column menus in a table (#330).

### Changed

- The copy and cut keys put the selection on the clipboard as HTML too, beside the Markdown and the typed payload, so other apps keep its structure and marks. The paste key reads HTML copied in other apps through the allow-list when there is no typed payload. On macOS and Windows this is the system's HTML format.
- The component library is pinned at `968039e`. For right-to-left text an app adds two lines under `[patch.crates-io]`; without them it builds as before, and long right-to-left paragraphs wrap wrongly. See `docs/integration.md`.

### Fixed

- Right-to-left paragraphs longer than one row wrap in reading order, and the caret, clicks, Home, End, Up and Down follow the drawn row.
- Enter keeps indentation in code blocks (#319). With one text block selected, Enter puts the caret at its start (#329).
- On macOS, Command-Left and Command-Right move to the line edges. Hold Shift to select (#324).

- Tab and Shift-Tab inside a code block indent and outdent its lines by two spaces instead of moving the block (`editor_commands::indent_code`, `outdent_code`).
- The block menu, a code block's languages and a callout's icons can be used with the keys alone: Command-/ (Control-/ off macOS) opens the block menu, whose Language and Icon rows open those lists, and the arrows, Enter and Escape work in them. New: `BlockAction::Language`, `BlockAction::Icon`, `EditorState::picker_focus`, `open_picker`, `step_picker` and `choose_picker_focus`.
- Two replicas that both turn the last block into one without text, such as a divider, at the same time no longer end up with two empty paragraphs after it: the extra one a repair added is removed (#134).
- A small table costs about what its rows and cells need: 10,000 two-by-two tables read from Markdown peak at about 30 MB, down from about 470 MB (#240).
- Marked text has a temporary underline and the active conversion clause has a solid line (#321). The block menu announces the focused row as the arrow keys move (#323).
- With the input methods of macOS, a clause being converted in Japanese no longer shows as selected text or opens the format toolbar, and a Korean word typed syllable by syllable is one undo step again: the range an input method selects in its marked text stays a caret here (#782).
- Pasting many blocks into a long document, and undoing it, take time in proportion to the blocks: 100,000 blocks pasted at the start of a 100,000-block document now take about 0.3 s to work out instead of 3.9 s, and the undo 0.9 s instead of 12.7 s (#136).
- Opening a list of callout icons or code languages brings the focused choice into view (#331).
- VoiceOver on macOS now says what the editor tells assistive technology, such as what find found and that blocks were moved or turned into another type: the message is the live region's value as well as its name, and the region has a size, so a list that clips does not leave it out.

## 1.1.0, 2026-12-24

The first release since 1.0.0 with new features. The stable surface only grows: an app written for 1.0.0 compiles unchanged. An app still on 1.0.0-rc.9 also takes the table changes listed under 1.0.0-rc.10, Breaking.

Upgrade every app that shares documents together. 1.0.0 and earlier do not know the new block types (equation, columns, embed, button, synced block): they keep them and draw each as a block they do not know.

### Added

- Embeds (`isonomic_editor::Embed`, `Command::InsertEmbed`): a block that shows something of the app's, drawn by an `extend::EmbedView` the app registers with `ExtensionsBuilder::embed`; `Host::pick_embed` and `Host::open_embed`. An embed nothing draws is a card with its title and fallback text.
- Synced blocks: one shared document shown and edited in every place that holds it. New: `Host::shared_open`, `keeps_shared` and `shared_create`, `Editor::shared_save`, `shared_version`, `shared_updates_since`, `shared_apply_update`, `shared_documents` and `refresh_fallbacks`, `Change::SharedEdited` (guide: `docs/synced-blocks.md`).
- Templates: `Editor::fragment`, `Command::InsertFragment`, `Host::templates` and `Host::template`.
- Buttons: a block that runs an action when pressed, `Command::InsertButton`, `ExtensionsBuilder::buttons`, `Host::pick_button` and `Host::action`.
- Equations, as a block and inline, kept as TeX and drawn as Unicode text.
- Columns: drag a block to another's right edge, and drag the bar between columns to set their widths.
- Other people's carets and selections: `Editor::presence_update`, `receive_presence`, `expire_presence`, `remove_peer`, `peers` and `Peer`.
- Screen readers: rows, menus and the text that holds the caret have roles, and moves, menu actions and find results are announced.
- In the crates underneath (not the stable surface): comments, suggestions, version history, a change feed and agent sessions in `editor-store`.
- `editor-service`, a headless crate with the document tools for agents and other languages: `doc.read`, `doc.edit` and `doc.stream` as JSON calls, with their JSON Schemas.
- Live editing, in `isonomic_editor::live` (guide: `docs/live.md`): `Editor::link` joins an editor to a channel over a `Transport` the app gives, and the `Link` sends edits and carets, merges what arrives, sends again what was lost and tells its `LinkState`. `Agent` edits without a view, apart from the person, and joins a channel too. `LocalChannel` joins editors in one process. New: `Error::Edit`.
- HTML import through the allow-list: `editor_formats::from_html` and `from_html_with_limits` read paragraphs, headings, lists and to-dos, quotes, code, dividers, tables, marks, links of safe schemes and dates, and leave out everything else, keeping the text of elements they do not know. Held to the limits as the Markdown reader is.
- HTML for the clipboard: `Editor::selection_html` gives the selection as HTML, as other apps take it, and `Command::PasteHtml` pastes HTML through the allow-list, cell by cell over selected cells and as written in a code block. The editor's own copy and paste keys use them once the platform clipboard carries an HTML flavor (R5).
- An importer for other apps' exports: `Editor::import` (with `isonomic_editor::import::Format` and `Unknown`) and `editor_formats::import` read canonical JSON, Markdown, HTML or plain text under the limits and list what the editor does not have, kept as text, as a code block or as an unknown block, or left out. Markdown front matter is kept as a code block.
- Fuzz targets for loading, updates, the Markdown, HTML and JSON readers, the importer and paste. Every test pass runs them on their seeds and seeded mutations; `fuzz/` runs them coverage-guided.
- Markdown keeps text colors and named highlights as `<span data-color="…">` and `<mark data-color="…">` and reads them back. Markdown written from colored text changes accordingly; text with no color or only the default highlight is written as before.
- An app can keep collapsed toggles for its user: `Editor::collapsed_toggles`, `Editor::set_collapsed_toggles` and `Change::Folded`.
- Code blocks color their code by the language they keep.
- The insert menu groups its rows under headers (Basic blocks, Advanced blocks, Media, an app's groups, Other). `MenuEntry` has a `group` and a `group` builder; a manifest's menu row may give `group` at API level 3, and `API_LEVEL` is 3.
- A callout's icon opens a list of icons to choose from, and a callout's children are drawn inside its background.
- `[[` opens a page-link picker: the mention menu held to the host's pages.
- Each block reads left to right or right to left by its own text: one that reads right to left has its text, marker, indent, handle and quote bar at the right. Left and Right go over the character drawn on that side in mixed text. In right-to-left text the caret and clicks are still misplaced, and a paragraph longer than one row is not drawn properly, until the component library's text layout changes (R4 in `docs/requests.md`).

### Changed

- Large documents open faster, and find searches only what changed, large documents in the background.
- The component library is named by its current address, `https://github.com/isonomic-org/isonomic-ui-kit`, now at commit `f086d9a`. An app that patches the library to a local copy patches this address (and the former one if it still names it); see `docs/integration.md`.

## 1.0.0, 2026-12-13

The first stable release. It is 1.0.0-rc.10 with nothing changed in the code: the editor, the document format, the saved bytes and the API an app compiles against are those of 1.0.0-rc.10, and from here they follow semantic versioning. The stable surface is what the `isonomic-editor` crate names (`docs/api.md`) and the extension API (`docs/extending.md`). `docs/integration.md` lists the issues known at release, among them one new entry: an undo or redo after some long runs of table edits on two replicas can fail to return (BUG-20 in `docs/qa/bugs.md`).

## 1.0.0-rc.10, 2026-12-10

Tenth release candidate: tables are complete in the view. Cells are selected by drag, Shift-click and Shift with the arrows; selected cells copy, cut and paste as a table; columns take widths, a wide table scrolls sideways, and only the columns in view are built; grips and menus insert, move, duplicate, clear and delete rows and columns, and rows, columns and column borders are dragged; find and replace reach the cells; rows and cells carry roles for assistive technology. Breaking for apps whose users meet tables (see Breaking); the API an app compiles against only grows.

### Breaking

- A horizontal wheel or swipe over a table wider than its row now scrolls the table sideways and is not passed on to what holds the editor; so is an upright wheel with Shift held. Over a table that fits, and anywhere else, wheels reach the parent as before.
- A table's block menu now starts with the Header row and Header column switches and has no Move up or Move down rows; it ends with Duplicate, Copy link and Delete. In an editor that shows block menus, space is kept right of each table and under its last row for the bars that add a column and a row.
- A table's columns are laid out anew: a column with a width is that many rems wide and the others share the rest of the row equally, at least six rems each. A table wider than its row scrolls sideways where it used to be cut off at the row's edge.
- Find (Command-F) looks in table cells too, and replace and replace all change them: the match find selects can be a `Selection::CellText`, which an app hears in `Change::Selection`, and one replace-all, in blocks and cells alike, is one undo step.
- In a table cell, Shift with an arrow, Shift with a word move, Shift-Home and Shift-End grow the selection in the cell's text, and where it would leave the cell they select cells (`Selection::Cells`); before they did nothing there. Home and End go to the edges of the caret's line in a cell, where before they did nothing.
- A text selection that starts outside a table and is dragged onto one of its cells now ends past the table, taking it whole, where before it ended in the text nearest the pointer.
- Text typed through the platform's input with cells selected now replaces the anchor cell's text, as typed keys already did.
- A paste with the caret or a selection in a table no longer puts blocks next to the table: one table, or text holding a tab, goes in cell by cell, and anything else goes into the cell as text (see Added). Copying selected cells now copies them as a table, where before it copied nothing.
- `Copied::payload` is empty, and the clipboard holds the text alone, when the typed payload would pass the paste size limit.
- A compact editor takes a pasted table as a paragraph per row, its cells joined by tabs, where before it left the table out.

### Added

- Table grips and menus: a grip on the row and the column under the pointer, and on those of the caret's cell, selects the row or column (Shift extends) and opens its menu: insert, move, duplicate, clear and delete, and a column's alignment, each one undo step. Bars under the last row and right of the last column add one. Rows and columns drag by their grips, with a line where they land and Escape to put them back; a column's border drags its width, and a double click clears it; one undo step a drag. `editor_gpui::ROW_MENU`, `COLUMN_MENU`, `HEADER_SWITCHES`, `TABLE_FLAGGED`, `TableLines`, `EditorState::open_table_menu`.
- A table past a limit says so over its first row.
- Wide tables: sideways scroll by wheel, swipe or a scrollbar along the bottom of the part of the table in view, and to the caret's cell when the caret moves out of view. Only the cells of the columns in view are built, and each row is as tall as its tallest cell, also one scrolled out of view.
- Find and replace in table cells, a table's cells row by row and then column by column. In a document just opened, find reads table rows only as far as it steps, so the match it goes to is the next one in the document; the count in the search bar grows, and says it is searching, until the background read has read every row.
- Table rows and cells carry roles for assistive technology: a table of the whole table's size and a row with its place for each table row, and for each cell a cell, a column header (header row) or a row header (header column), named by its text.
- `docs/api-more.md`, the guide's second part, with tables; `docs/keys.md` lists the keys in a table; `docs/integration.md` names what an editor from before tables does with them.
- In the crates underneath (not the stable surface): `editor_commands::find_all`, `replace_found`, `replaceable_found`, `selection_found`, `Found` and `FoundIn`. The view's `Find::matches` gives `Found` values, and `Find::complete` says whether every cell was searched.
- Selecting cells with the pointer: a drag from a cell selects its text, then the cells from there to the one under the pointer, and the table and the blocks up to the pointer once it leaves the table; a Shift-click grows the selection to the cell clicked; a double click in a cell selects a word, a triple click the cell's text. Selected cells, and every cell of a table a text or block selection takes whole, are drawn on the selection fill; `EditorView::cell_shown_selected` says whether a cell is. New in `editor_commands`: `cells_between`, `text_over_table` and `blocks_between`.
- Copy, cut and paste of cells. Selected cells copy as a table of their own, with their column settings, and the header row and column only when the first row or column is among them; the clipboard text is that table in Markdown. Cut clears the cells in one undo step and removes no row or column. A paste with the caret or cells selected in a table goes in cell by cell from the caret's cell or the top-left selected cell, right and down, replacing their text and adding rows and columns at the end where the pasted table is larger: one table (typed payload or Markdown) or text holding a tab, lines as rows and tabs between cells. One text block goes in at the caret, or in place of the anchor cell's text; anything else as the text of its blocks joined by line breaks. Paste as plain text puts the text in the cell as written. A paste past a limit changes nothing, and each paste is one undo step. New in `editor_commands`: `table_paste`, `table_paste_grid`, `table_paste_plain`, `tab_grid` and `Grid`.
- Selected cells keep their place through another replica's row and column moves; a removed row or column leaves the selection, and with none left the table is selected as a block (heard as `Change::Selection`).

## Earlier

1.0.0-rc.9 is in [`CHANGELOG-rc9.md`](CHANGELOG-rc9.md); 1.0.0-rc.8 is in [`CHANGELOG-rc8.md`](CHANGELOG-rc8.md); 1.0.0-rc.7 is in [`CHANGELOG-rc7.md`](CHANGELOG-rc7.md); 1.0.0-rc.6 is in [`CHANGELOG-rc6.md`](CHANGELOG-rc6.md); 1.0.0-rc.5 is in [`CHANGELOG-rc5.md`](CHANGELOG-rc5.md); 1.0.0-rc.4 is in [`CHANGELOG-rc4.md`](CHANGELOG-rc4.md); 1.0.0-rc.1 to 1.0.0-rc.3 are in [`CHANGELOG-rc1-rc3.md`](CHANGELOG-rc1-rc3.md).
