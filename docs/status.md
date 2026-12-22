# Status

Newest first.

Earlier entries: [`status-2026-12-13.md`](status-2026-12-13.md), [`status-2026-12-13-1.0.md`](status-2026-12-13-1.0.md), [`status-2026-12-10-rc10.md`](status-2026-12-10-rc10.md), [`status-2026-12-10-rc9.md`](status-2026-12-10-rc9.md), [`status-2026-12-09-media.md`](status-2026-12-09-media.md), [`status-2026-12-09-tables.md`](status-2026-12-09-tables.md), [`status-2026-12-09-rc8.md`](status-2026-12-09-rc8.md), [`status-2026-12-09-rc7.md`](status-2026-12-09-rc7.md), [`status-2026-12-09-m4.md`](status-2026-12-09-m4.md), [`status-2026-12-09-rc6.md`](status-2026-12-09-rc6.md), [`status-2026-12-09-rc5.md`](status-2026-12-09-rc5.md), [`status-2026-12-09-rc4.md`](status-2026-12-09-rc4.md), [`status-2026-12-09-rc3.md`](status-2026-12-09-rc3.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-04.md`](status-2026-12-04.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).

## 2026-12-22: right-to-left and mixed-direction text

- A block reads the way its first strong character does, else as the nearest block before it, else as the interface (`editor_model::block_direction`). Nothing is stored, so documents and formats do not change. One that reads right to left has its text, bullet, number or box, indent, handle, disclosure, quote bar and callout icon at the right, and is dragged from there; a drop beside a block goes to its left. Code, tables and media stay at the left; each cell follows its own text.
- Left and Right, with Shift too, go over the character drawn on that side (`editor_model::visual_step`), in blocks and in cells, and leave a block for the one read next or before. A selection collapses to its end drawn that way. Home and End go to the ends of the text where it has right-to-left characters.
- **Not right yet, and not fixable here:** inside right-to-left text the caret is drawn beside the wrong letter and clicks, Up and Down land on the wrong one; a right-to-left paragraph longer than one row is not drawn properly, as before this change. R4 in `docs/requests.md` now says exactly what the component library has to change.
- An empty block, or one of digits, that follows right-to-left text is crossed the way that text reads, so Left goes on through it.
- `unicode-bidi`, already built for the text system, is a direct dependency of `editor-model`.
- Tests: `editor-model/tests/direction.rs`, `editor-gpui/tests/direction.rs`, and the end-to-end scenario `right_to_left_rows_and_arrows`. B9, B10 and B15 in `docs/spec/view.md` say what is built.

## 2026-12-22: synced blocks, headless half

- A standard `synced` block: the ID of a shared document and a copy of its start (`editor_model::synced`, `Synced`). The content is a document of its own, in its own store.
- `editor_commands`: `blocks_to_share` and `turn_into_synced` move blocks into a shared document, `insert_synced` places one again, `unsync` puts copies of its blocks in the page. A shared document holds no synced block.
- `editor_store::JointHistory`: stores that join one history number their undo steps from one count, so undo and redo follow the order things were done in across documents. A store of its own behaves as before.
- `editor_formats`: `synced_fallback`, `read_fallback` and `expand_synced`. Readable Markdown, HTML and plain text write what a synced block shows; the lossless forms keep the block.
- Until the view half is in, the block is drawn as an unknown block.
- Specification: B53 in the new `docs/spec/synced.md`; B20 now points to it. Tests: `editor-blocks/tests/synced.rs`, `editor-store/tests/joint_history.rs`.

## 2026-12-22: buttons

- A standard `button` block: a label, the name of an action and plain arguments (`editor_model::button`, `ActionButton`). A click, or Enter or Space while it is selected, runs `insert_template`, the app's command of that name, or `Host::action`. A read-only editor runs host actions only.
- `Command::InsertButton`; `ExtensionsBuilder::buttons` offers Button in the insert menu, filled by `Host::pick_button`.
- Specification: B52 in `docs/spec/embeds.md`. Tests: `editor-blocks/tests/buttons.rs`, `editor-gpui/tests/buttons.rs`.

## 2026-12-22: templates

- `Editor::fragment(blocks)` writes blocks as a fragment for the app to keep; `Command::InsertFragment` and `editor_commands::insert_template` put copies of them in as one undo step, with fresh IDs and links between the blocks pointing at the copies.
- `Host::templates` and `Host::template`: the insert menu lists the host's templates under a header of their own.
- `block_link` and `linked_block` moved to `editor-commands` (still exported by `editor-gpui`), and `EditorEvent` to a file of its own.
- Specification: B51 in `docs/spec/embeds.md`. Tests: `editor-blocks/tests/templates.rs`, `editor-gpui/tests/templates.rs`, `isonomic-editor/tests/commands.rs`.

## 2026-12-22: embeds, view half

- `extend::EmbedView`, `EmbedCx` and `EmbedHandle`, registered with `ExtensionsBuilder::embed(engine, title, view)`: an app draws the embeds of an engine it links. The guard, `faults`, `is_suspended` and `resume` go by engine (`embed/grid`). A misnamed or repeated engine is `ExtendError::Embed`.
- A press or Enter gives the view the keyboard; Escape gives it back. No editor key reaches the document while the keyboard is inside.
- Where nothing draws an embed its row is a card with the title, the fallback text and Open.
- `Host::pick_embed` and `Host::open_embed`. The insert menu has a row per engine when there is a host (`Specs::with_rows`, `EMBED_GROUP`).
- Fixed: a menu row that turned an empty paragraph into a block without text dropped the row's properties.
- `examples/embed` has a tally the demo keeps itself, shown in an embed.
- Specification: B50. Guide: `docs/extending-more.md`. Tests: `editor-gpui/tests/embeds.rs`, `isonomic-editor/tests/extend.rs`, `examples/embed/tests/demo.rs`.

## 2026-12-22: embeds, headless half

- A standard `embed` type: a block that stands for something another engine holds. It keeps the engine's name, the app's own reference, a title, plain fallback text and a height in rows, each held to a limit (`editor_model::embed`, `Embed`). It has no text and no children.
- `editor_commands::insert_embed`, `EditorState::insert_embed` and `Command::InsertEmbed` put one in as one undo step. An engine name that does not fit, or a reference past its limit, is refused; a long title or fallback is cut.
- Canonical JSON and lossless Markdown keep the whole block. Readable Markdown, HTML and plain text write the title and the fallback, never the reference.
- Until the view half is in, the block is drawn as an unknown block.
- Specification: B50 in the new `docs/spec/embeds.md`. Tests: `editor-blocks/tests/embeds.rs`.

## 2026-12-22: sync sessions

- `editor_store::SyncSession` (B45, `docs/spec/live.md`): keeps a store in step with every replica on one channel, over frames of bytes the caller carries. Frames may be lost, repeated or shuffled; messages over the frame size are cut into parts and put back together, one part of an update a flush. It names no transport and reads no clock.
- Tests: `crates/editor-store/tests/sync.rs` (two editors and an agent on a seeded bad channel, six frame sizes, resending, newcomers, a compacted document, damaged frames), and a fuzz target, `sync`, for what a hostile peer may say.
- Not here yet: a link in the `isonomic-editor` crate, and the adapter over the SDK's documents interface.

## 2026-12-14: window tests for the editing keys

- New `editor-gpui/tests/editing_keys.rs`: typed block prefixes (headings, lists, to-dos, quotes, code, divider) and one left as text mid-line; mark keys on a selection and their pending form at a caret, and typing at the end of bold text; Tab and Shift-Tab on list items; the block-type keys; select-all in steps; Enter and Backspace leaving lists, quotes and joining blocks.
- No behavior changed and no defect found.

## 2026-12-13: roles and announcements

- Each row tells assistive technology what it is, with its text as its name: heading with its level, list item with its place, to-do as a check box with its state, toggle open or shut, code, quote, callout, divider, table of contents, image, file and bookmark; an app's type is a group (`row_roles`). Tables keep their own roles.
- The insert menu and the block menu are menus of menu items. The selected item is marked selected and followed by assistive technology while the text keeps the keyboard; a checked row is a checked menu item.
- New: `EditorState::announcement` and `Announcement`. Moves by key, menu or drag, indent and outdent, conversions, duplicate and delete from the block menu, and the menus opening are said through a polite live region.
- Tests: `editor-gpui/tests/screen_reader.rs`, and unit tests in `row_roles` and `announce`. Not yet checked with a screen reader on macOS.
- B15 in `docs/spec/view.md` and `docs/FEATURES.md` row 101 say what is built.

## 2026-12-13: find in large documents

- Find keeps each block's matches with its revision: an edit, undo, redo or import searches again only the blocks it changed, and stepping through matches searches nothing. Before, every edit with the bar open and every step searched the whole document.
- In a document of 2,000 blocks or more a new query searches the 256 blocks from the selection's on at once, selects the first match after the selection among them, and searches the rest on a background task over the snapshot. The bar reads "N found, searching" until the answer comes; a newer query or closing the bar drops the older answer; blocks edited meanwhile, searched or not, are searched again when it arrives, so the result is the same as a search of the whole document. With no match near the selection, the first one after it is selected when the answer comes, if the selection has not moved.
- Matching passes over ASCII characters that cannot start a match without folding their case.
- New: `editor_commands::Needle` (a folded query searched block by block) and, for tests, `Find::blocks_searched`. Tests: `editor-gpui/tests/find_large.rs`.
- B20 (`docs/spec/integration.md`) and `docs/FEATURES.md` row 88 say what is done.

## 2026-12-13: opening large documents

- A cold open of 50,000 paragraphs, the store alone, takes 564 ms on a 4-core Linux machine, from 973 ms; 10,000 paragraphs take 79 ms, from 116 ms. B16's budget for 50,000 blocks is 1 s behind a skeleton; the Intel test Mac has not been measured.
- The tree's ordering setting is now set on the empty replica before the saved bytes are imported. Set after, it made the replication library decode the whole tree and build its value, then drop it.
- The scan that keeps deleted blocks' IDs from being reused reads only the maps of nodes the open did not read already, in the order the replica stores them, instead of every node's map in tree order.
- New: `cargo run --release -p editor-store --example block_open`, run by CI's `table-open` job, prints the two opens beside their budgets and checks nothing. The cell opens of B35 are a little faster too (on this machine, one table of 50,000 cells to its first screen in 49 ms).
- B16 in `docs/spec/view.md` has the new times and says where the rest goes.



## 2026-12-13: Equations

- A standard `equation` type: its text is the TeX source, kept as plain text, edited as code, with the result drawn under it set as Unicode text (`editor_formats::typeset_tex`: Greek letters, operators, relations, arrows, superscripts and subscripts, fractions, roots, `\mathbb`, upright function names; what it does not know it keeps as written; any input gives text). Two dollar signs at the start of a paragraph make one, and the insert menu has it.
- Inline equations: an atom (`editor_model::equation_atom`, `equation_of`) holding its source, drawn set as text. `editor_commands::inline_equation` turns the selected text into one, or puts an empty one at the caret; `set_equation` changes or removes one; `toggle_inline_equation`, on Command-Shift-E, does the first, or puts an equation beside the caret back into its source, selected, to edit and turn back. One undo step each.
- Markdown writes a block as a fence in the language `math` and an inline equation as a code span between dollar signs (`` $`x^2`$ ``), and reads both back; a code block in the language `math` goes into a tagged fence so it stays code, and a dollar sign at either end of written text is escaped. HTML writes `\[…\]` and `\(…\)` for a page's own maths script; plain text the source.
- Tests: `crates/editor-blocks/tests/equations.rs`, `crates/editor-gpui/tests/equations.rs`, and the typesetter's own in `crates/editor-formats/src/tex.rs`. The result is set as text on one line, not laid out as two-dimensional maths.

## 2026-12-13: version history

- `Store::checkpoint`, `checkout`, `restore` and `compact`, and `editor_store::diff`: a version is named by a small `Checkpoint`, opened read-only, compared with another, made current again as one undo step, and the history before it trimmed once every known replica is past it (the saved bytes of a document edited 1,000 times shrink by more than four times in the test). Tests: `crates/editor-store/tests/history.rs`.

## 2026-12-13: suggestion mode

- `editor_store::Suggestions` (B14): a transaction is recorded as a suggestion instead of applied, kept beside the document as a replicated record of its own, and accepted (applied where its text is now, as one undo step) or rejected, one suggestion at a time. The spec said suggestion marks and pending blocks in the document; it now says beside the document, which is what was built, so that nothing pending ever reaches the document, its formats or other apps. Tests: `crates/editor-store/tests/suggestions.rs`.

## 2026-12-13: Columns in the view

- A list of columns is one row of the index and draws its columns side by side, each as wide as its share, with each column's blocks one under another and each block with its own handle (`crates/editor-gpui/src/columns_view.rs`). Rows drawn inside a row are noted after it in the drawn order, so motion, hit-testing and the caret reach them.
- A block dragged by its handle to the right edge of another block's row (the last 15% of its width, at least three rems) shows an upright line there, and let go makes or joins a list (`move_beside`); anywhere else a drag works as before. The innermost row under the pointer is the drop target, so a drop beside or between blocks in a column lands there.
- The bar between two columns drags their widths, trading width between those two only, none under the least share, one undo step a drag. Read-only editors show no bar.
- A click picks the nearest text by height, then by width, so a click in a column reaches that column; Up and Down skip a leaf beside the caret's, so Down from a column goes below the list and Up from below goes back into the column under the caret.
- A table is not put in a column, nor wrapped in one (`can_place_beside`).
- Tests: `crates/editor-gpui/tests/columns.rs` (the drag, side-by-side rows, typing in a column, undo, the width bar, Up and Down) and the share arithmetic in `columns_view.rs`.

## 2026-12-13: fuzz targets

- Seven fuzz targets in `tests/support/fuzz.rs` (`load`, `update`, `markdown`, `html`, `json`, `import`, `paste`). `cargo test -p editor-qa --test fuzz` runs each on its seeds (the corpus, the fixture folders, saved bytes and updates), on `fuzz/regressions/<target>/` and on 300 seeded mutations; a local run of 6,000 mutations a target found nothing. `fuzz/` is a crate outside the workspace for coverage-guided runs (`fuzz/README.md`). Spec: `docs/spec/integration.md`, B17.
- What a reader returns is checked as a fragment: an empty input reads as nothing, and the empty paragraph a whole document ends with is added on paste or open, not by the reader.

## 2026-12-13: importer

- `editor_formats::import` reads another app's export as canonical JSON, Markdown, HTML or plain text (`Format`, from a file name or sniffed from the content) under the caller's limits, and lists what the editor does not have (`Unknown`). Markdown front matter is kept as a code block. `Editor::import` makes a new editor from it, every block with a fresh ID and no undo step. Spec: `docs/spec/formats.md`, Importers.
- Tests: `crates/editor-blocks/tests/import.rs` (formats by name and content, the report for HTML, Markdown and JSON, limits on every path) and `import_reads_another_apps_export_and_lists_what_it_does_not_have` in `crates/isonomic-editor/tests/api.rs`.

## 2026-12-13: HTML import

- `editor-formats` reads HTML through the allow-list (`from_html`, `from_html_with_limits`; `docs/spec/formats.md`, HTML). The reader is a pure function, linear in its input, and held to the limits: past the paste limit it refuses, text past the text limit is cut and named, lists past the depth limit go in at the deepest level, and a table past a limit is kept as text.
- Tests: `crates/editor-blocks/tests/html_import.rs` (the export reads back to the same export for the tour and the tables corpus, limits, seeded mixes of hostile markup, inputs shaped to be slow) and a new fixture folder `corpus/fixtures/html-in` (6 cases).
- HTML for the clipboard: a copy gives the selection as HTML as well (`Copied::html`, `EditorState::copy_html`, `Editor::selection_html`), and `EditorState::paste_html` and `Command::PasteHtml` paste HTML through the allow-list: as blocks, as text when it is one line, cell by cell over selected cells, and as its text in a code block. Tests: `crates/isonomic-editor/tests/clipboard_html.rs`.
- Not yet: the editor's own copy and paste keys reading and writing an HTML flavor, which the platform clipboard does not carry yet (R5). An app that reaches one uses the two calls above.

## 2026-12-13: presence

- Presence: `editor_store::Presence` keeps other replicas' names and selections as anchors from versioned bytes (stale, own and damaged updates are dropped; peers expire by the caller's clock). The view draws each peer's selection and caret in a color of its own. `Editor::presence_update`, `receive_presence`, `expire_presence`, `remove_peer` and `peers`, and the type `Peer`, are added to the stable surface. Nothing of it is written to the document: tests check that the version, the saved bytes and undo stay as they were. Tests: `crates/editor-store/tests/presence.rs`, `crates/isonomic-editor/tests/presence.rs`.

## 2026-12-13: change feed

- `Store::subscribe` (B20): a feed of change summaries in commit order, each numbered and tagged with its origin (`Origin::Local(intent)`, `Unrecorded`, `Undo`, `Redo`, `Remote`) and the replicas whose edits it holds. A feed past its capacity gets one `FeedItem::Resync` in place of what it missed. Tests: `crates/editor-store/tests/feed.rs`.

## 2026-12-13: agent sessions

- `editor_store::AgentSession` (B14): an agent edits through a replica of its own made with `Store::fork`, so its edits are attributed to it and undone apart from the person's. Its typed tools are one transaction each with the `Agent` intent; a stream of text goes in piece by piece from an anchor and is one undo step. `Store::author_at`, `Store::text_authors` and `Store::block_author` name the replica that wrote a character or made a block. Tests: `crates/editor-store/tests/agents.rs`.

## 2026-12-13: comments

- `editor_store::Comments` (B20): comment threads stored beside the document as their own replicated record. A thread is on a range, held as anchors, or on a block; it is answered, resolved, reopened and deleted without touching the document, syncs between replicas, and resolves to where its text is now. Tests: `crates/editor-store/tests/comments.rs`.

## 2026-12-13: end-to-end suite passes on macOS

- Run by hand on GitHub's macOS machines after the suite moved to the main thread: 121 of 121 scenarios pass headless, with 169 screenshots from the Metal renderer. Windows and Linux pass in the same run. `docs/integration.md` and `docs/PROGRESS.md` say so.

## 2026-12-13: end-to-end suite on the main thread

- On macOS every scenario but the catalogue check failed at once: the platform is made only on the main thread, and the standard test runner plays each test on a thread of its own. The suite now has its own runner (`crates/editor-gpui/tests/e2e_harness/`) that plays the scenarios in turn on the main thread, with the standard runner's filters, flags and output, so `qa/e2e/run.sh` reads it as before. All 121 pass on Linux with it.

## 2026-12-13: colors kept in Markdown

- Markdown keeps text colors and named highlights: `<span data-color="red">text</span>` and `<mark data-color="blue">text</mark>`, read back as the same marks; a highlight in the default color stays `==text==`. Names of 1 to 32 lowercase letters, digits and `-` are written; others are dropped. The mapping is in `docs/spec/integration.md`.
- Tests: `crates/editor-formats/tests/markdown_colors.rs`, and the reader's once-only search for a tag with no closer.
## 2026-12-13: end-to-end runner shows its failures

- `qa/e2e/run.sh` prints the first failures of a failed step into the job's output, so a run can be read without its saved logs.

## 2026-12-13: collapsed toggles kept by the app

- An app can keep which toggles a user collapsed: `Editor::collapsed_toggles` lists them, `Change::Folded` says they changed (by a click, a key, the selection opening one, or an edit turning one into another kind), and `Editor::set_collapsed_toggles` puts them back after opening. Folding stays out of the document. `docs/api.md` has an example.
- Tests: `crates/isonomic-editor/src/folds_tests.rs`, `crates/editor-gpui/tests/tier_two.rs`.
## 2026-12-13: end-to-end runner on macOS

- `qa/e2e/run.sh` stopped after the suite on macOS: its older shell calls an empty array unbound, and no logged UI bug is open, so the bug table was empty. The script now writes an empty table there.

## 2026-12-13: insert menu groups

- The insert menu shows its rows under group headers: Basic blocks, Advanced blocks and Media for the standard blocks, an app's own groups (`MenuEntry::group`), and Other for an app row that names none. A query keeps rows together under their headers, the groups in the order of their best row; Up and Down step over the headers. `InsertMenu::groups` names the headers shown.
- Manifests: a menu row may give `group`, at API level 3 (`API_LEVEL` is now 3). A manifest below level 3 that gives it is refused.
- Tests: `crates/editor-blocks/tests/menu_groups.rs`, `crates/editor-gpui/tests/insert_menu_groups.rs`, manifest fixtures `good-menu-group` and `bad-group-level`.

