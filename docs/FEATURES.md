# Features

Every feature the specification names, and where it stands. The list follows the specification's sections (`docs/spec.md`) and the milestones in B21; `docs/status.md` has the detail of each change.

**done**: built and tested. **partial**: built in part, or built and not yet checked where the specification asks (by hand, on macOS). **missing**: not built.

Count: 101 features. 68 done, 24 partial, 9 missing.

## Document model and store (B4, B5)

| # | Feature | Status | Notes |
|---|---|---|---|
| 1 | Block tree with stable 128-bit IDs, never reused | done | |
| 2 | Content kinds: rich text, plain text, none | done | |
| 3 | Child policies (none, any, a fixed set) | done | |
| 4 | Inline text with mark runs and its invariants | done | |
| 5 | Inline atoms (one placeholder character with attributes) | partial | In the model and every format. Mentions and dates, the inline atoms the view offers, are drawn and inserted by typing `@`; no other kind of atom is drawn or inserted from the view |
| 6 | Unknown block types kept intact | done | Drawn as the unknown block: one row naming the type, with the first line of its text; selected, moved, copied and deleted as a block, never typed into, converted or searched; its children stay editable |
| 7 | Prop schema with defaults | done | |
| 8 | Prop migration by schema version | done | `BlockSpec::migrate` and `Registry::set_migrate`: a block whose saved version is older reads through its type's migration |
| 9 | Tunes on every block | partial | Stored and serialized; `background` (`editor_blocks::BACKGROUND_TUNE`) colors a block's row in one of six theme colors, set by `editor_commands::set_tune`; `align` (`editor_blocks::ALIGN_TUNE`) sets the rows of a block's text at the start, centered, at the end or justified |
| 10 | Snapshots with a revision per block | done | |
| 11 | Transactions: atomic, normalized, one change summary | done | |
| 12 | Origins and actors on every transaction | partial | Intent recorded; actors beyond the local replica not yet |
| 13 | Undo and redo, coalesced by intent | done | Undo and redo end with the normalization pass; a document's starting content is no undo step |
| 14 | Per-actor undo | done | |
| 15 | Anchors resolved through the store | done | |
| 16 | Sync by version; sessions (B45) | done | |
| 17 | Version checkpoints, read-only checkout, diff | missing | |
| 18 | History compaction | missing | |
| 19 | Chunked updates over SDK frames | missing | Waits on S1 |
| 20 | Tables: ordered rows, columns, keyed cells | done | Rows and columns are ordered lists and cells are keyed by row and column, so edits made at once on different replicas merge with no repair; cells are read after opening, rows on screen first (B32 to B36) |

## Commands and normalization (B7, B8)

| # | Feature | Status | Notes |
|---|---|---|---|
| 21 | Insert text | done | |
| 22 | Delete character, word, selection | done | |
| 23 | Delete to line start or end | partial | Command-Backspace and Command-Delete on macOS, Control-Shift with them elsewhere; tested in headless windows, not yet checked on macOS |
| 24 | Split block | done | |
| 25 | Join with the block before or after | done | |
| 26 | Indent and outdent | done | |
| 27 | Move blocks up and down | done | |
| 28 | Toggle mark | done | |
| 29 | Set and remove a link | done | |
| 30 | Convert block type | done | |
| 31 | Toggle to-do | done | |
| 32 | Select all in steps: text, block, document | done | |
| 33 | Duplicate blocks | done | |
| 34 | Paste a fragment as text or blocks | done | In a table, a paste goes in cell by cell, or as text in a cell (row 50) |
| 35 | Normalization: deterministic, idempotent, no-op on a valid document | done | Runs after every transaction, import, undo and redo |
| 36 | Leaving containers with Enter or Backspace | done | |
| 37 | Block selection: Escape lifts, arrows and Shift extend | partial | Escape lifts text to its blocks, Up and Down step, Shift moves the far end from an anchor, so it grows and shrinks back (`lift_selection`, `step_blocks`, `BlockRange`); a selection whose first block is hidden steps from its first block drawn. Tested in headless windows, not yet checked on macOS |
| 38 | Cell selection inside tables | partial | A drag from a cell selects its text, then the cells from there to the one under the pointer, then the table and the blocks up to the pointer once it leaves the table; Shift-click grows the selection to a cell; a double click selects a word in a cell and a triple click its text; Shift with an arrow grows a cell's text and, where it would leave the cell, the cells from there; Escape lifts a cell's text to the cell and cells to the table; with cells selected, Backspace and Delete clear them, typing replaces the anchor cell's text, a mark key marks all their text, and Command-C and Command-X copy and cut them as a table, each one undo step. Selected cells are drawn on the selection fill and keep their place through another replica's row moves and removals. Tested in headless windows, not yet checked on macOS |
| 39 | Islands (tables, columns) select whole | partial | Tables: a text selection that starts outside a table, by Shift with an arrow or a drag, takes the table whole and ends past it; deleting it removes the table with the text around it. There are no column layouts yet |

## Blocks (B6)

| # | Feature | Status | Notes |
|---|---|---|---|
| 40 | Paragraph | done | |
| 41 | Heading, levels 1 to 3 | done | |
| 42 | Bulleted list | done | |
| 43 | Numbered list, numbered at render | done | |
| 44 | To-do with a box to tick | done | |
| 45 | Quote | done | |
| 46 | Divider | done | |
| 47 | Code block with a language | partial | A button above the code says its language and opens a list of sixteen, plain text first; choosing one is one undo step (`editor_commands::set_prop`). Read-only shows the name only. Tested in headless windows, not yet checked on macOS. The code is colored by its language: the component library's highlighter, the light one with no syntax tree, knows all sixteen |
| 49 | Toggle and toggle heading, collapsing their children | partial | One type with a `level` (0 a toggle list, 1 to 3 a toggle heading). The triangle and Command-Enter collapse it; the caret steps over hidden rows and selecting inside opens it. Collapsing is the view's and is not saved with the document; an app that keeps it per user reads `Editor::collapsed_toggles` after each `Change::Folded` and puts it back with `Editor::set_collapsed_toggles`. Tested in headless windows, not yet checked on macOS |
| 48 | Callout | partial | An `icon` prop, a muted background and the icon before the text. Pressing the icon opens a list of sixteen icons; choosing one is one undo step (`editor_commands::set_prop`), Escape or a second press closes it, and a read-only editor shows the icon with nothing to press. Children are drawn inside the callout's background, from its left edge, the last one closing it. Tested in headless windows, not yet checked on macOS |
| 50 | Table | partial | In the standard set: an insert menu row (three by three, a header row), its commands run by name, Markdown, JSON and HTML. The view draws it as rows of cells, each cell a text leaf: a click puts the caret in a cell, and typing and input methods work there; cells are read as rows are drawn and in the background; Tab, Enter and the arrows move through the cells and in and out of the table; cells are selected by a drag, Shift-click and Shift with an arrow (row 38). Selected cells copy as a table, cut clears them, and a paste goes in cell by cell, adding rows and columns at the end, or as text in a cell. Find and replace reach the cells, and the rows and cells carry the roles table, row, cell and column or row header, with their places, the table's size and each cell's text as its name. Columns take their set widths in rems and share the rest of the row, never narrower than six rems; a wider table scrolls sideways by wheel, swipe, scrollbar or the caret, builds only the cells in view, and keeps each row as tall as its tallest cell. Grips, bars, menus and drags are row 90. Tested in headless windows, and the 10,000 by 200 table at the cell limit in the scale tests, not yet checked on macOS. The header row does not stay in view while a long table scrolls, and moves of rows and columns are not announced to assistive technology |
| 51 | Image, file, bookmark | done | Image and file blocks through the app's `Host`: chosen from the insert menu, kept by `store` with progress, Retry and Remove on failure, drawn from `image`, a file opened by `open_file`. Bookmark: an address typed in its row, its preview from `preview_link` asked once and kept |
| 52 | Columns | partial | A block dragged to the right edge of another makes or joins a list of up to six columns, drawn side by side; a bar between columns drags their widths, one undo step a drag; an emptied column goes and a lone one gives its blocks back. Markdown and JSON keep them, readable Markdown writes their blocks in order. Tested in headless windows, not yet checked on macOS; a table cannot go in a column |
| 53 | Equation (block and inline) | partial | An equation block (`$$`, or Equation in the insert menu) edits its TeX source and draws the result set as Unicode text under it; Command-Shift-E turns selected text into an inline equation, drawn set as text, and puts one beside the caret back into its source. Markdown writes a `math` fence and `` $`…`$ ``, and reads them back. Tested in headless windows, not yet checked on macOS; the result is set as text, not laid out as two-dimensional maths |
| 54 | Mention, date, page link | done | Mentions of people, pages and an app's kinds from the host, saved with their label, drawn as `@label` with the host's current label; a click opens one through `open_mention`. Dates without a host (Today, Tomorrow, Yesterday, a typed ISO date and time), drawn `9 Dec 2026`, written `@2026-12-09` to Markdown and read back, `<time>` in HTML. Page links are mentions of kind `page` |
| 55 | Table of contents | partial | Lists headings and toggle headings by level (`editor_commands::outline`); pressing one takes the caret there. Tested in headless windows, not yet checked on macOS |
| 56 | View, grid and canvas blocks | done | `embed` block (B50); apps add engines |
| 57 | Synced block, button, template, AI block | partial | Templates (B51), buttons (B52), synced (B53) |

## Marks (B4)

| # | Feature | Status | Notes |
|---|---|---|---|
| 58 | Bold, italic, underline, strike, inline code | done | Keys and the toolbar |
| 59 | Link | done | Link bar, Command-K, Command-click opens allowed schemes, through the app's `Host::open_link` when it gives one |
| 60 | Highlight | partial | Toolbar button and Command-Shift-H, in the default color where text has none; a named highlight is kept and drawn in the theme's light color of that name. Tested in headless windows, not yet checked on macOS |
| 61 | Text color | partial | Six theme colors from the toolbar's Color row, drawn in the text; a swatch shows as on only when all of the selection has its color. Tested in headless windows, not yet checked on macOS. Markdown keeps it as `<span data-color="red">text</span>`, and a highlight in another color than the default as `<mark data-color="blue">text</mark>`, both read back; the clipboard's typed payload keeps it too |
| 62 | Expanding and non-expanding marks at the trailing edge | done | |
| 63 | Pending marks at a caret | done | |

## Input (B10)

| # | Feature | Status | Notes |
|---|---|---|---|
| 64 | Keyboard motion by character, word, line, document | done | |
| 65 | End and Up/Down at a soft wrap | done | |
| 66 | Input rules (`# `, `- `, `1. `, `[] `, `> `, ```` ``` ````, `---`) | done | |
| 67 | IME composition, one undo step, UTF-16 at the boundary | partial | Built; marked text fires no input rule or menu until committed and follows edits from other replicas. Not yet verified on macOS with Japanese, Chinese and Korean |
| 68 | Click, Shift-click, double and triple click | done | |
| 69 | Drag selection with edge auto-scroll | done | |
| 70 | Drag and drop of blocks by the handle | partial | A press on the handle picks up the block or the block selection it is in; a line shows where it would go (before, after, or a level in as first children), Escape puts it back, letting go is one undo step (`editor_commands::move_blocks`). Tested in headless windows, not yet checked on macOS. Held past the top or bottom, the rows scroll and the line follows the row at the edge |
| 71 | Files dropped from outside go to `Host` | done | With a host, files dropped from outside the app make an image or file block each where they land, one undo step for all, kept through `Host::store`; a line shows where they would go. Without a host nothing changes |
| 72 | Copy and cut as Markdown | done | |
| 73 | Paste Markdown as text or blocks | done | |
| 74 | Paste as plain text | done | Command-Shift-V, one paragraph per line, one undo step; checked on macOS |
| 75 | Typed payload attached to copied text | done | Copy and cut attach the fragment as canonical JSON to the Markdown text; paste reads it, with fresh IDs, and falls back to Markdown. Checked with the macOS clipboard |
| 76 | Paste images through `Host` | done | With a host, an image on the clipboard makes an image block, kept through `Host::store`; an image of more than 32 MiB is left out |
| 77 | HTML on the clipboard | partial | Copy and cut put the selection on the clipboard as HTML too, and paste reads HTML from other apps through the allow-list when there is no payload (`Editor::selection_html` and `Command::PasteHtml` for an app's menus). macOS and Windows use the system's HTML; on Linux it stays in the app. To check by hand with other apps on macOS and Windows |
| 78 | Submit policy for compact editors | partial | `SubmitPolicy::Submit`: Enter sends `EditorEvent::Submitted`, Shift-Enter splits; the Compact preset sets it. Tested in headless windows, not yet checked on macOS |

## Chrome (B11)

| # | Feature | Status | Notes |
|---|---|---|---|
| 79 | Insert menu on `/`, filtered, with hover and press | done | Grouped: rows stay together under headers (Basic blocks, Advanced blocks, Media, then an app's groups, and Other for an app row that names none), the groups in the order of their best row; the keys step over the headers. Extensible: an app's rows, from a spec or a manifest (`group` from API level 3) |
| 80 | Block handle with the grab cursor, hover and press | done | The open hand at rest and the closed hand while it drags, as the component library's rule for something a person drags; a press without a drag opens the block menu |
| 81 | Block menu: turn into, duplicate, move, delete | done | Turn into offers the types of the document's own registry |
| 82 | Block menu: tunes, copy link to block | partial | Copy link puts `#block-` and the ID on the clipboard; a command-click on such a link goes to the block, opening the toggles around it (`EditorState::follow_block_link`). A row of alignments and a row of background swatches set or clear the block's alignment and background, by pointer or by Up, Down and Enter |
| 83 | Moving through the block menu and toolbar with the keys | partial | Command-/ (Control-/ off macOS) opens the block menu of the caret's block; Up, Down and Enter in the block menu; its Language row on a code block and Icon row on a callout open those lists, where the arrows, Enter and Escape move, choose and close, also when the pointer opened them; Option-F10 gives the toolbar the keys, Left, Right, Enter and Escape move, press and leave, into the row of colors too. The row or button the keys are on is marked. Tested in headless windows, not yet checked on macOS |
| 84 | Format toolbar on selected text | done | |
| 85 | Link bar | done | |
| 86 | Placeholder in an empty block | done | While the caret is in it: the paragraph's invitation, and the type's name in headings, lists, to-dos, quotes, callouts and toggles (`hint_for`). Code draws its own leaf and shows none |
| 87 | Find, with every match shaded | done | In blocks and in table cells, row by row; table rows not read yet are read as find reaches them, so the match it goes to is always the next one |
| 88 | Replace and replace all, one undo step | done | Built and tested, in blocks and table cells alike. An edit searches again only the blocks it changed, and a new query in a document of 2,000 blocks or more searches the blocks near the selection at once and the rest in the background (B20) |
| 89 | Mention and page-link pickers from `Host` | done | `@` opens the mention menu with the host's hits, grouped by kind (people, pages, dates and the app's own); replaced searches are dropped. Page links are mentions of kind `page`; `[[` opens the page-link picker, the same menu held to pages (no dates of its own, the host asked for `page` only), and a typed `]]` ends its query |
| 90 | Table grips | partial | A grip at the left edge of a row and one over the top edge of a column, or of the view when the table's top has scrolled out, show for the row and column under the pointer and those of the caret's cell; a press selects the row or column (Shift extends from the selected ones) and letting go opens its menu: insert, move, duplicate, clear and delete, and for a column its alignment. Bars under the last row and right of the last column add one. A grip dragged a quarter of a rem moves the selected rows or columns, with a line where they land, scrolling at the edges; Escape puts them back; one undo step. The border right of a column drags its width, 2 to 60 rems, one undo step a drag; a double click clears it. Read-only and compact editors show none. Tested in headless windows and end to end, not yet checked on macOS |
| 91 | Presets: Document, Compact, ReadOnly | partial | `EditorState::set_preset`. Compact: fewer block types (`COMPACT_KINDS`) in the menu, keys and input rules, no handle or block menu, Enter submits. ReadOnly: no edits, undo or redo, no handle, menus, toolbar or language list. Tested in headless windows, not yet checked on macOS. A Compact paste is held to Compact's types: other types with text become paragraphs, those without are left out (`editor_commands::restrict_fragment`). Compact is as tall as its text, growing and shrinking with it (`EditorState::grows`); a host holds it to a height by putting it in a parent that scrolls |
| 92 | Explicit cursors on every interactive element | done | I-beam on text, the pointing hand with hover and press on every button, row, box, color swatch, toggle triangle, table of contents entry, code language button and language in its list; the open hand on a block handle and the closed hand while blocks are dragged |

## Rendering and performance (B9, B16)

| # | Feature | Status | Notes |
|---|---|---|---|
| 93 | Flat rows, only the rows in view drawn | done | |
| 94 | The first screen from a saved top, then the whole document | done | |
| 95 | Budgets met at 10,000 blocks on the Intel Mac | partial | Typing and the first frame inside; opening the whole document and the 50,000-block open over |

## Formats and host (B12, B13)

| # | Feature | Status | Notes |
|---|---|---|---|
| 96 | Canonical JSON, round-trip and golden files | done | |
| 97 | Markdown in and out, fenced fallback for other types | done | |
| 98 | HTML export and import | done | Import reads through the allow-list (`from_html`, `from_html_with_limits`), held to the limits |
| 99 | Limits on load, paste, import and remote update | done | |
| 100a | Importer for other apps' exports | done | `editor_formats::import` and `Editor::import`: canonical JSON, Markdown (front matter kept as a code block), HTML and plain text, held to the limits, with a list of what the editor does not have, kept or left out |
| 100 | `Host` trait (images, files, links, mentions) | done | `Host` (`editor_gpui::host`): images, picking and storing files, opening files and links, bookmark previews and mentions, each call guarded against panics |

## Later milestones (B6, B14, B15, B20)

| # | Feature | Status | Notes |
|---|---|---|---|
| 101 | Extension API, agents, comments, presence, change feed, accessibility, bidirectional text | partial | The extension API is stable and always built (rc.8): an app's block types, and views for its types without text, guarded against panics and slowness. Accessibility (B15): roles, the caret's text, changes, find; no macOS reader pass. Direction per block, arrows as drawn; wrapping waits on R4. Rest: S1 |
