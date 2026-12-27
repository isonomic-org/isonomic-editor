# Status

Newest first.

Earlier entries: [`status-2026-12-13.md`](status-2026-12-13.md), [`status-2026-12-13-1.0.md`](status-2026-12-13-1.0.md), [`status-2026-12-10-rc10.md`](status-2026-12-10-rc10.md), [`status-2026-12-10-rc9.md`](status-2026-12-10-rc9.md), [`status-2026-12-09-media.md`](status-2026-12-09-media.md), [`status-2026-12-09-tables.md`](status-2026-12-09-tables.md), [`status-2026-12-09-rc8.md`](status-2026-12-09-rc8.md), [`status-2026-12-09-rc7.md`](status-2026-12-09-rc7.md), [`status-2026-12-09-m4.md`](status-2026-12-09-m4.md), [`status-2026-12-09-rc6.md`](status-2026-12-09-rc6.md), [`status-2026-12-09-rc5.md`](status-2026-12-09-rc5.md), [`status-2026-12-09-rc4.md`](status-2026-12-09-rc4.md), [`status-2026-12-09-rc3.md`](status-2026-12-09-rc3.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-04.md`](status-2026-12-04.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).

## 2026-12-27: the block menu and its lists by keys

- Found in the check by hand on macOS: no key opened the block menu, and a code block's languages and a callout's icons took only the pointer. Command-/ (Control-/ off macOS) now opens the block menu of the caret's block, with the keys on its first row; a code block's menu starts with Language and a callout's with Icon, which open those lists with the keys on the block's own choice. The arrows move through a list, round at the ends, with a ring on the choice and its name announced; Enter takes it as one undo step and puts the caret back in the block; Escape closes it. A list opened by the pointer takes the keys too. Tests: `editor-gpui/tests/menu_keys.rs`.

## 2026-12-27: one trailing paragraph after concurrent repairs

- BUG-16 (#134) is fixed: a commit in which a repair adds the trailing paragraph names it in its commit message. After an import, undo or redo, of several such empty paragraphs at the end the one with the lowest ID stays, and each replica removes the others it added itself while they are still empty, so text typed into one before a sync is kept. The known issue is gone from `docs/integration.md`. 18 of the 20 logged defects are fixed.

## 2026-12-27: small tables cost what they hold

- A table's cells and row revisions stay in one map until it holds 512 entries, and are split into 256 shared pieces only then (#240). Each table used to make 512 pieces on its first cell, about 47 KB however small it was. The `table_memory` example (`cargo run --release -p editor-qa --example table_memory -- 10000`) reads 10,000 two-by-two tables from Markdown: the process peaks at about 30 MB, down from 474 MB. Large tables are split as before, so an edit still copies only the piece it touches.

## 2026-12-27: HTML on the clipboard

- The component library is pinned at 968039e, which carries HTML beside the text on the clipboard (R5, met for HTML). Copy and cut put the selection there as HTML as well as Markdown with the typed payload; paste reads the payload first, then HTML from other apps through the allow-list, then the text as Markdown. HTML that holds nothing falls back to the text. `EditorState::paste_clipboard` is the paste with all three.
- Feature 77 stays partial until a copy into and a paste from other apps is checked by hand on macOS and Windows.

## 2026-12-26: input method and clipboard scenarios

- Two end-to-end scenarios: `nothing_fires_while_composing` (marked text that looks like `/`, `- ` or `# ` opens no menu and fires no input rule; the committed `/` opens the menu) and `copied_blocks_paste_with_fresh_ids` (blocks copied and pasted come back with IDs of their own). The catalogue has 123 scenarios.
- With the scenarios for composing, remote edits while composing, Markdown copy and cut, paste as plain text and the typed payload, they are the macOS checks of features 67, 74 and 75. On GitHub's macOS machines all 123 scenarios pass headless, and each of those nine passes in an ordinary window on the system clipboard. Features 74 and 75 are done. Feature 67 still wants one pass with the system's Japanese, Chinese and Korean input methods, which a hosted machine cannot type with.
- `qa/e2e/run.sh` stops a windowed scenario after `EDITOR_E2E_LIMIT` seconds, plays only the scenarios in `EDITOR_E2E_ONLY` (the workflow's `only` input), and prints why one failed. On GitHub's macOS machines a window player sometimes never starts after a few have run, with no output; such a scenario now fails in its time instead of holding up the run.

## 2026-12-24: release 1.1.0

- The workspace version is 1.1.0; `CHANGELOG.md` has the release notes. The tag `v1.1.0` goes on the release commit on `main`.
- The stable surface only grew since 1.0.0.

## 2026-12-24: component library moved

- The component library is pinned at `f086d9a` (was `ef4cf32`). No code in this repository changed for it.
- An app that takes the library from a local copy uses that commit or a later one.
- Tests: the whole workspace and the window end-to-end suite pass on Linux. macOS and Windows end-to-end run from the pull request's branch.

## 2026-12-22: synced blocks, the app's side

- `Host::keeps_shared` and `Host::shared_create`: with a host that keeps shared documents, a block's menu has Turn into synced block, and a synced block's has Copy synced block and Unsync. Commands: `TurnIntoSynced`, `InsertSynced`, `Unsync`.
- `Editor::shared_save`, `shared_version`, `shared_updates_since`, `shared_apply_update` and `shared_documents`, by the shared document's ID; `Error::NotOpen` for one that is not open.
- `Editor::refresh_fallbacks` writes current copies into the page. Copies, HTML, plain text and readable Markdown give what a shared document says now.
- With the caret in a synced block, commands on the selection go to its shared document, and `Editor::focus` gives the keyboard back to it. `can_undo` and `can_redo` count the shared documents' steps.
- Specification: B53. Guide: `docs/synced-blocks.md`. Tests: `isonomic-editor/tests/shared.rs`, `editor-gpui/tests/synced.rs`.

## 2026-12-22: synced blocks, view half

- A synced block is drawn in a frame, by an editor view of its own over its shared document. Every block of the page with the same ID shares one state, so they change in the same frame.
- The arrows go in and out at the edges, Enter goes in, Escape comes out, and a selection that crosses the edge takes the block whole. Undo and redo go through the page and its shared documents in one order (`EditorState::can_undo_any`, `can_redo_any`).
- `Host::shared_open` gives a shared document (`SharedDoc`: bytes and a replica number). While it is loading, missing or without a host the row shows the copy the page keeps.
- `Change::SharedEdited` tells the app which shared document changed.
- `Specs::without`: a set of types less one, which shared documents are made with so that they hold no synced block.
- Undo and redo moved from `state.rs` to `synced.rs`.
- Specification: B53. Tests: `editor-gpui/tests/synced.rs`.

## 2026-12-22: embeds, headless half

- A standard `embed` type: a block that stands for something another engine holds. It keeps the engine's name, the app's own reference, a title, plain fallback text and a height in rows, each held to a limit (`editor_model::embed`, `Embed`). It has no text and no children.
- `editor_commands::insert_embed`, `EditorState::insert_embed` and `Command::InsertEmbed` put one in as one undo step. An engine name that does not fit, or a reference past its limit, is refused; a long title or fallback is cut.
- Canonical JSON and lossless Markdown keep the whole block. Readable Markdown, HTML and plain text write the title and the fallback, never the reference.
- Until the view half is in, the block is drawn as an unknown block.
- Specification: B50 in the new `docs/spec/embeds.md`. Tests: `editor-blocks/tests/embeds.rs`.

## 2026-12-22: synced blocks, headless half

- A standard `synced` block: the ID of a shared document and a copy of its start (`editor_model::synced`, `Synced`). The content is a document of its own, in its own store.
- `editor_commands`: `blocks_to_share` and `turn_into_synced` move blocks into a shared document, `insert_synced` places one again, `unsync` puts copies of its blocks in the page. A shared document holds no synced block.
- `editor_store::JointHistory`: stores that join one history number their undo steps from one count, so undo and redo follow the order things were done in across documents. A store of its own behaves as before.
- `editor_formats`: `synced_fallback`, `read_fallback` and `expand_synced`. Readable Markdown, HTML and plain text write what a synced block shows; the lossless forms keep the block.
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

## 2026-12-22: document tools

- New headless crate `editor-service` (B14): `serve` and `serve_json` answer `doc.read`, `doc.edit` and `doc.stream` on an `AgentSession`, and give the update to send on. `TOOLS` has the JSON Schema of each. An edit is one transaction and one undo step of the caller's own; a refused call changes nothing and says why.
- B14 now says what is built: a stream appends text, and blocks go in with an edit.
- Tests: `crates/editor-service/tests/service.rs`, and a fuzz target, `service`, whose seeds are the schemas' examples.
- Not here yet: operations on a table's cells, and the wire calls in the SDK that this crate would answer.

## 2026-12-22: live links

- `isonomic_editor::live` (B45, guide in `docs/live.md`): `Editor::link` joins an editor to a channel over a `Transport` the app gives; the link sends edits and carets, merges what arrives and tells its state. `live::Agent` edits without a view and joins the same way. `live::LocalChannel` joins editors in one process. New: `Error::Edit`.
- `examples/live`: two windows on one document, each of which can go offline and come back, and an agent that writes a paragraph while people type.
- Tests: `crates/isonomic-editor/tests/live.rs` (carets, undo apart, small frames, leaving and coming back, a loaded document, a channel that loses two frames in three) and `examples/live/tests/live.rs`.
- Named checkpoints a session receives are not passed on by the link yet: the crate has no history calls to use them with.

## 2026-12-22: the caret's text and find results for screen readers

- The text that holds the caret, a block's or a cell's, is a text field for assistive technology, with its characters, words, visual lines, their places on screen, and the caret or selection. Each block is a field of its own, named by its type, so moving to another block is read as a move and moving within the text as a caret move. While the insert or block menu is open its selected item has the focus instead (`focused_text`). The UI framework had what this needs already, so request R6 is withdrawn.
- **Fixed:** the editor's own element had no role, so assistive technology was told that nothing in it had the focus, and the selected items of the insert and block menus were not followed. It is now a group named "Editor".
- Finding says where it is, in the words of the search bar: "3 of 12" for a new query, a step or a replacement, "No matches", and "Replaced 5 matches" after replacing all. A search that goes on in the background, or while table rows are read, says "1 of 256, searching" and then the whole count when it is done. Typing in the text with the bar open says nothing. New: `Find::summary`, the words the bar shows.
- Tests: `editor-gpui/tests/screen_reader.rs`, and unit tests in `focused_text` that read the nodes back the way assistive technology does. Not yet checked with a screen reader on macOS.

## 2026-12-22: right-to-left and mixed-direction text

- A block reads the way its first strong character does, else as the nearest block before it, else as the interface (`editor_model::block_direction`). Nothing is stored, so documents and formats do not change. One that reads right to left has its text, bullet, number or box, indent, handle, disclosure, quote bar and callout icon at the right, and is dragged from there; a drop beside a block goes to its left. Code, tables and media stay at the left; each cell follows its own text.
- Left and Right, with Shift too, go over the character drawn on that side (`editor_model::visual_step`), in blocks and in cells, and leave a block for the one read next or before. A selection collapses to its end drawn that way. Home and End go to the ends of the text where it has right-to-left characters.
- **Not right yet, and not fixable here:** inside right-to-left text the caret is drawn beside the wrong letter and clicks, Up and Down land on the wrong one; a right-to-left paragraph longer than one row is not drawn properly, as before this change. R4 in `docs/requests.md` now says exactly what the component library has to change.
- An empty block, or one of digits, that follows right-to-left text is crossed the way that text reads, so Left goes on through it.
- `unicode-bidi`, already built for the text system, is a direct dependency of `editor-model`.
- Tests: `editor-model/tests/direction.rs`, `editor-gpui/tests/direction.rs`, and the end-to-end scenario `right_to_left_rows_and_arrows`. B9, B10 and B15 in `docs/spec/view.md` say what is built.

## 2026-12-22: sync sessions

- `editor_store::SyncSession` (B45, `docs/spec/live.md`): keeps a store in step with every replica on one channel, over frames of bytes the caller carries. Frames may be lost, repeated or shuffled; messages over the frame size are cut into parts and put back together, one part of an update a flush. It names no transport and reads no clock.
- Tests: `crates/editor-store/tests/sync.rs` (two editors and an agent on a seeded bad channel, six frame sizes, resending, newcomers, a compacted document, damaged frames), and a fuzz target, `sync`, for what a hostile peer may say.
- Not here yet: the adapter over the SDK's documents interface.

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

