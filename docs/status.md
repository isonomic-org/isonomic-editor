# Status

Newest first.

Earlier entries: [`status-2026-12-13.md`](status-2026-12-13.md), [`status-2026-12-13-1.0.md`](status-2026-12-13-1.0.md), [`status-2026-12-10-rc10.md`](status-2026-12-10-rc10.md), [`status-2026-12-10-rc9.md`](status-2026-12-10-rc9.md), [`status-2026-12-09-media.md`](status-2026-12-09-media.md), [`status-2026-12-09-tables.md`](status-2026-12-09-tables.md), [`status-2026-12-09-rc8.md`](status-2026-12-09-rc8.md), [`status-2026-12-09-rc7.md`](status-2026-12-09-rc7.md), [`status-2026-12-09-m4.md`](status-2026-12-09-m4.md), [`status-2026-12-09-rc6.md`](status-2026-12-09-rc6.md), [`status-2026-12-09-rc5.md`](status-2026-12-09-rc5.md), [`status-2026-12-09-rc4.md`](status-2026-12-09-rc4.md), [`status-2026-12-09-rc3.md`](status-2026-12-09-rc3.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-04.md`](status-2026-12-04.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).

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

## 2026-12-13: Equations

- A standard `equation` type: its text is the TeX source, kept as plain text, edited as code, with the result drawn under it set as Unicode text (`editor_formats::typeset_tex`: Greek letters, operators, relations, arrows, superscripts and subscripts, fractions, roots, `\mathbb`, upright function names; what it does not know it keeps as written; any input gives text). Two dollar signs at the start of a paragraph make one, and the insert menu has it.
- Inline equations: an atom (`editor_model::equation_atom`, `equation_of`) holding its source, drawn set as text. `editor_commands::inline_equation` turns the selected text into one, or puts an empty one at the caret; `set_equation` changes or removes one; `toggle_inline_equation`, on Command-Shift-E, does the first, or puts an equation beside the caret back into its source, selected, to edit and turn back. One undo step each.
- Markdown writes a block as a fence in the language `math` and an inline equation as a code span between dollar signs (`` $`x^2`$ ``), and reads both back; a code block in the language `math` goes into a tagged fence so it stays code, and a dollar sign at either end of written text is escaped. HTML writes `\[…\]` and `\(…\)` for a page's own maths script; plain text the source.
- Tests: `crates/editor-blocks/tests/equations.rs`, `crates/editor-gpui/tests/equations.rs`, and the typesetter's own in `crates/editor-formats/src/tex.rs`. The result is set as text on one line, not laid out as two-dimensional maths.
