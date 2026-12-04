# Features

Every feature the specification names, and where it stands. The list follows the specification's sections (`docs/spec.md`) and the milestones in B21; `docs/status.md` has the detail of each change.

**done**: built and tested. **partial**: built in part, or built and not yet checked where the specification asks (by hand, on macOS). **missing**: not built.

Count: 101 features. 59 done, 27 partial, 15 missing.

## Document model and store (B4, B5)

| # | Feature | Status | Notes |
|---|---|---|---|
| 1 | Block tree with stable 128-bit IDs, never reused | done | |
| 2 | Content kinds: rich text, plain text, none | done | |
| 3 | Child policies (none, any, a fixed set) | done | |
| 4 | Inline text with mark runs and its invariants | done | |
| 5 | Inline atoms (one placeholder character with attributes) | partial | In the model and every format; no atom is drawn or inserted from the view |
| 6 | Unknown block types kept intact | done | Drawn as text, not yet as a generic placeholder block |
| 7 | Prop schema with defaults | done | |
| 8 | Prop migration by schema version | partial | `BlockSchema::migrated` registers a pure migration; the store keeps the version props were written at and migrates on read, never writing back until the props or type are edited (`editor-store/tests/migration.rs`). The JSON and Markdown formats do not carry the version, and tunes are not versioned |
| 9 | Tunes on every block | partial | Stored and serialized; no tune is defined or shown |
| 10 | Snapshots with a revision per block | done | |
| 11 | Transactions: atomic, normalized, one change summary | done | |
| 12 | Origins and actors on every transaction | partial | Intent recorded; actors beyond the local replica not yet |
| 13 | Undo and redo, coalesced by intent | done | |
| 14 | Per-actor undo | missing | Needs agent actors (M5) |
| 15 | Anchors resolved through the store | done | |
| 16 | Sync by version: export since, import | done | |
| 17 | Version checkpoints, read-only checkout, diff | done | `Store::checkpoint`, `checkout`, `diff`; a `Checkpoint` goes to and from bytes. Checkout copies the document, O(n) a call (`editor-store/tests/history.rs`) |
| 18 | History compaction | partial | `Store::compact` and `export_compacted` drop history before a checkpoint; undo is cleared and older checkpoints no longer check out. Nothing checks that every replica is past the cut |
| 19 | Chunked updates over SDK frames | missing | Waits on S1 |
| 20 | Tables: ordered rows, columns, keyed cells | missing | M3 |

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
| 34 | Paste a fragment as text or blocks | done | |
| 35 | Normalization: deterministic, idempotent, no-op on a valid document | done | |
| 36 | Leaving containers with Enter or Backspace | done | |
| 37 | Block selection: Escape lifts, arrows and Shift extend | partial | Escape lifts text to its blocks, Up and Down step, Shift moves the far end from an anchor, so it grows and shrinks back (`lift_selection`, `step_blocks`, `BlockRange`); a selection whose first block is hidden steps from its first block drawn. Tested in headless windows, not yet checked on macOS |
| 38 | Cell selection inside tables | missing | M3 |
| 39 | Islands (tables, columns) select whole | missing | M3 |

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
| 47 | Code block with a language | partial | A button above the code says its language and opens a list of sixteen, plain text first; choosing one is one undo step (`editor_commands::set_prop`). Read-only shows the name only. Tested in headless windows, not yet checked on macOS; the code is not yet colored by it |
| 48 | Callout | partial | An `icon` prop, a muted background and the icon before the text. The icon is a button that opens a list of ten icons; choosing one is one undo step, Escape or a second press closes it, read-only shows the icon only. Tested in headless windows, not yet checked on macOS. Children are drawn under it, outside its background |
| 49 | Toggle and toggle heading, collapsing their children | partial | One type with a `level` (0 a toggle list, 1 to 3 a toggle heading). The triangle and Command-Enter collapse it; the caret steps over hidden rows and selecting inside opens it. Collapsing is the view's and is not saved. Tested in headless windows, not yet checked on macOS |
| 50 | Table | missing | |
| 51 | Image, file, bookmark | partial | Standard blocks with no text. An image is drawn from `Host::resolve_image`, or a placeholder while loading or unavailable; a file and a bookmark are cards with the pointing hand and the hover and press wash that open through `Host::open_link`. They come from dropped files, pasted images, and a web address pasted into an empty paragraph. Markdown carries them as tagged fences; HTML exports them as `<img>` and links. Tested in headless windows, not yet checked on macOS. No resizing, captions, or bookmark previews from the host |
| 52 | Columns | missing | |
| 53 | Equation (block and inline) | missing | |
| 54 | Mention, date, page link | missing | Inline nodes can now be built (R3 met) |
| 55 | Table of contents | partial | Lists headings and toggle headings by level (`editor_commands::outline`); pressing one takes the caret there. Tested in headless windows, not yet checked on macOS |
| 56 | View, grid and canvas blocks | missing | Adapters live outside this repository |
| 57 | Synced block, button, template, AI block | missing | M5 |

## Marks (B4)

| # | Feature | Status | Notes |
|---|---|---|---|
| 58 | Bold, italic, underline, strike, inline code | done | Keys and the toolbar |
| 59 | Link | done | Link bar, Command-K, Command-click opens allowed schemes |
| 60 | Highlight | partial | Toolbar button and Command-Shift-H, in the default color where text has none; a named highlight is kept and drawn in the theme's light color of that name. Tested in headless windows, not yet checked on macOS |
| 61 | Text color | partial | Six theme colors from the toolbar's Color row, drawn in the text; a swatch shows as on only when all of the selection has its color. Tested in headless windows, not yet checked on macOS. Markdown drops it; the clipboard's typed payload keeps it |
| 62 | Expanding and non-expanding marks at the trailing edge | done | |
| 63 | Pending marks at a caret | done | |

## Input (B10)

| # | Feature | Status | Notes |
|---|---|---|---|
| 64 | Keyboard motion by character, word, line, document | done | |
| 65 | End and Up/Down at a soft wrap | done | |
| 66 | Input rules (`# `, `- `, `1. `, `[] `, `> `, ```` ``` ````, `---`) | done | |
| 67 | IME composition, one undo step, UTF-16 at the boundary | partial | Built; not yet verified on macOS with Japanese, Chinese and Korean |
| 68 | Click, Shift-click, double and triple click | done | |
| 69 | Drag selection with edge auto-scroll | done | |
| 70 | Drag and drop of blocks by the handle | partial | A press on the handle picks up the block or the block selection it is in; a line shows where it would go (before, after, or a level in as first children), Escape puts it back, letting go is one undo step (`editor_commands::move_blocks`). Held near or past the top or bottom, the drag scrolls the rows and the line follows. Tested in headless windows, not yet checked on macOS |
| 71 | Files dropped from outside go to `Host` | partial | Each file goes to `Host::store_file` in order, and an image or file block is made where it was dropped; a refusal is reported as `EditorEvent::FileRefused`. Tested in headless windows, not yet checked on macOS. No line shows where files would go while they are dragged over |
| 72 | Copy and cut as Markdown | done | |
| 73 | Paste Markdown as text or blocks | done | |
| 74 | Paste as plain text | partial | Command-Shift-V, one paragraph per line, one undo step; tested in headless windows, not yet checked on macOS |
| 75 | Typed payload attached to copied text | partial | Copy and cut attach the fragment as canonical JSON to the Markdown text; paste reads it, with fresh IDs, and falls back to Markdown. Tested in headless windows, not yet checked with the macOS clipboard |
| 76 | Paste images through `Host` | partial | An image or files on the clipboard go to `Host::store_file` and become image or file blocks. Tested in headless windows, not yet checked with the macOS clipboard |
| 77 | HTML on the clipboard | missing | Waits on R5 |
| 78 | Submit policy for compact editors | partial | `SubmitPolicy::Submit`: Enter sends `EditorEvent::Submitted`, Shift-Enter splits; in a code block Enter adds a line, and a read-only editor neither submits nor splits. The Compact preset sets it. Tested in headless windows, not yet checked on macOS |

## Chrome (B11)

| # | Feature | Status | Notes |
|---|---|---|---|
| 79 | Insert menu on `/`, filtered, with hover and press | done | Not yet grouped or extensible |
| 80 | Block handle with the grab cursor, hover and press | done | The open hand at rest and the closed hand while it drags, as the component library's rule for something a person drags; a press without a drag opens the block menu |
| 81 | Block menu: turn into, duplicate, move, delete | done | Turn into offers the types of the document's own registry |
| 82 | Block menu: tunes, copy link to block | partial | Copy link puts `#block-` and the ID on the clipboard; a command-click on such a link goes to the block, opening the toggles around it (`EditorState::follow_block_link`). No tunes |
| 83 | Moving through the block menu and toolbar with the keys | partial | Up, Down and Enter in the block menu; Option-F10 gives the toolbar the keys, Left, Right, Enter and Escape move, press and leave, into the row of colors too. The row or button the keys are on is marked. Tested in headless windows, not yet checked on macOS |
| 84 | Format toolbar on selected text | done | |
| 85 | Link bar | done | |
| 86 | Placeholder in an empty block | done | While the caret is in it: the paragraph's invitation, and the type's name in headings, lists, to-dos, quotes, callouts and toggles (`hint_for`). Code draws its own leaf and shows none |
| 87 | Find, with every match shaded | done | |
| 88 | Replace and replace all, one undo step | partial | Built and tested; find and replace run on the main thread, not off it as B20 asks |
| 89 | Mention and page-link pickers from `Host` | missing | |
| 90 | Table grips | missing | |
| 91 | Presets: Document, Compact, ReadOnly | partial | `EditorState::set_preset`. Compact: fewer block types (`COMPACT_KINDS`) in the menu, keys and input rules, no handle or block menu, Enter submits. ReadOnly: no edits, undo or redo, no handle, menus, toolbar or language list. Tested in headless windows, not yet checked on macOS. A Compact paste is held to Compact's types: other types with text become paragraphs, those without are left out (`editor_commands::restrict_fragment`), and what was left out or changed is reported (`EditorEvent::PasteHeld`), as is a paste over the limit. Compact does not yet grow with its text |
| 92 | Explicit cursors on every interactive element | done | I-beam on text, the pointing hand with hover and press on every button, row, box, color swatch, toggle triangle, table of contents entry, code language button and language in its list, callout icon and icon in its list, and file and bookmark card; the open hand on a block handle and the closed hand while blocks are dragged |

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
| 98 | HTML export and import | done | `editor_formats::from_html` reads through an allow-list: a tolerant tokenizer, the Markdown reader's limits, nesting capped, scripts, styles and frames dropped with their content, unsafe links dropped with their text kept. Export now writes line breaks, the code language, callouts, toggles and media blocks, and the tour reads back from its HTML (`editor-formats/tests/html_in.rs`) |
| 99 | Limits on load, paste, import and remote update | done | |
| 100 | `Host` trait (images, files, links, mentions, embeds) | partial | `editor_gpui::Host`: images, files and links, each with a default, and `NoHost`; links from the text and the cards open through it. Mentions and embeds are not in it yet |

## Later milestones (B6, B14, B15, B20)

| # | Feature | Status | Notes |
|---|---|---|---|
| 101 | Extension API, agents, comments, presence, change feed, accessibility, bidirectional text | missing | M4 to M6; the shared parts wait on S1, R4 and R6 |
