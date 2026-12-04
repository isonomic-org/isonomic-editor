# Status

Newest first.

## 2026-12-04: replace, highlight, paste as plain text, and the feature list

- The search bar has a replace field and two buttons. Replace changes the selected match and selects the next; with no match selected it selects the next one first and changes nothing. Replace all changes every match as one undo step. A replacement keeps the marks of the first character it replaces; in code it stays plain. Enter in the field is Replace. The buttons show the pointing hand and take the library's hover and press wash.
- `editor_commands::replace_matches` builds the transaction. It skips matches that are stale, off grapheme boundaries, past the text or overlapping, and puts the caret after the last replacement.
- The format toolbar has a Highlight button, and Command-Shift-H highlights, in the color Markdown's `==` reads as (`default`). A second press takes it away; at a caret it highlights what is typed next.
- Command-Shift-V pastes as plain text: `editor_formats::from_plain_text` makes one paragraph per line and reads no Markdown.
- The clipboard actions moved from `view.rs` to `clipboard.rs`, which keeps `view.rs` under the size limit.
- `docs/FEATURES.md` lists the 101 features the specification names, each done, partial or missing.
- The specification said find and replace run off the main thread. They run on it, so the specification now says so and names the move as still to do (B20).
- New tests: `editor-blocks/tests/replace.rs` (headless) and `editor-gpui/tests/replace.rs`. Both backends, Linux.

**Not built yet:** text color, regular expressions and whole-word matching in the search, and moving the search off the main thread. **Not checked:** how the wider bar looks by hand or on macOS.

## 2026-11-29: the format toolbar

- While text is selected, a toolbar floats above the selection, or under it near the top of the window. Its buttons bold, italicize, underline, strike, mark as code and link the selection. A button shows as on when all of the selected text has its mark, and a second press takes the mark away. The buttons show the pointing hand and take the library's hover and press wash.
- It hides while the pointer is still dragging a selection, while a menu or the link bar is open, and when the selection's start is not drawn. Link opens the link bar.
- `editor_commands::selection_has` says whether all of the selected text has a mark; `toggle_mark` uses the same test.
- New test `tests/toolbar.rs`. Both backends, Linux.

**Not built yet:** highlight and text color, and moving through the toolbar with the keys. **Not checked:** how it looks by hand or on macOS. The buttons are text labels, because the icon set has no format icons. Like any floating bar it covers the text under it while it shows; a pointer test now drops the selection before it clicks a to-do's box.

## 2026-11-29: the block handle and the block menu

- Every row now has a space on its left where a handle shows while the pointer is over the row. Pressing the handle selects the block and opens the block menu where it was pressed. The handle and the menu's rows show the pointing hand and take the library's hover and press wash.
- The menu turns a block that holds text into any type that holds text (the insert menu's entries), and duplicates, moves up, moves down or deletes the block. Each is one undo step. Escape, or a press outside the menu, closes it.
- Duplicate is a new command, `editor_commands::duplicate_blocks`: the copies, with what is nested in them and fresh IDs, go after the last selected block and come out selected. It places blocks the way paste already does; the two now share that code.
- New tests: `tests/block_menu.rs` (the handle opens, selects and closes; each action, and undo) and a headless one in `editor-blocks/tests/editing.rs`. Both backends, Linux.

**Not built yet:** dragging by the handle, tunes, copy link to block, and moving through the menu with the keys. **Not checked:** how the handle looks and lines up beside headings by hand; its height is one line of body text.

## 2026-11-29: the cursor and the menu's hover and press states

- The library sets no cursor on its own, so the view now asks for one. Text shows the I-beam. The box of a to-do shows the pointing hand, because a press ticks it. Insert menu rows show the pointing hand and take the library's hover and press wash, unless the row is already selected. The menu itself shows the arrow.
- Links inside text keep the pointing hand that the library gives them.
- A new test (`tests/cursor.rs`) moves the pointer over text, over a to-do's box, back over its text, and beside a paragraph. Both backends, Linux.
- The component library pin moves to the commit that adds the press tint and the cursor check.

**Not checked:** how it looks on a real display. The view's cursor is only read back in tests.

## 2026-11-29: the first screen measured on the Intel Mac

macOS 15.7 on a 2.6 GHz six-core Intel laptop, release build, `cargo run --release -p editor-gpui --example frames` at `a6bc9dc`, 10,000 blocks. Three runs, each started with the one-minute load average under 2 (1.86 to 1.97); the five- and fifteen-minute averages were still raised from earlier work (4.2 to 4.7 and 6.9 to 7.3), so the machine was not fully quiet.

| | run 1 | run 2 | run 3 |
|---|---|---|---|
| first frame from the saved top (60 blocks) | 8.2 ms | 7.9 ms | 8.2 ms |
| of which reading the top, drawing | 3.9, 4.3 ms | 3.6, 4.3 ms | 3.9, 4.3 ms |
| swapping in the whole document, drawing thread | 7.7 ms | 7.1 ms | 7.6 ms |
| first frame from the whole saved document | 357 ms | 361 ms | 349 ms |
| typing a character a frame, mean and 99th | 4.88, 5.47 ms | 5.37, 12.54 ms | 5.04, 14.48 ms |
| the caret moving down a row, mean and 99th | 5.01, 5.77 ms | 5.12, 6.04 ms | 5.07, 6.04 ms |

- Opening to the first frame is inside its 150 ms budget when the host shows the saved top first. Opening the whole saved document is still about 350 ms, now off the drawing thread and behind the preview.
- Typing stays inside its 8 ms budget on the mean; its 99th percentile reached 12.5 and 14.5 ms in two of the three runs, which the raised background load may explain. Not yet checked on a quiet machine.
- The example now draws 36 rows a frame where earlier Mac runs drew 21; the cause is not yet looked into, so compare with older figures with care.

**Not checked yet:** the swap by hand.

## 2026-11-29: the first screen before the whole document is read

- A host can save the top of a document beside it: `EditorState::save_top(blocks)` gives the first top-level blocks and what is under them as the canonical JSON (`editor_formats::to_json_head`). `EditorState::preview` makes a state from it at once. A preview draws, scrolls and moves the selection, and refuses edits, undo and redo (`is_read_only`). When `EditorState::load` has read the whole document, `EditorView::set_state` swaps it in; the selection carries over, since blocks keep their IDs.
- The saved document's own format is unchanged; the top is a second, small blob, and a host without it opens as before.
- `cargo run --release -p editor-gpui --example frames`, 10,000 blocks, on Linux (four cores, a virtual machine, load average about 3): opening from saved bytes is 227 ms to the first frame (220 ms reading off the drawing thread, 7.4 ms drawing); from a 60-block saved top it is 5.2 ms (2.4 ms reading, 2.8 ms drawing), and swapping in the whole document later takes 9.9 ms of the drawing thread. One run each.
- New test `tests/preview.rs`.

**Not checked yet:** timings on the Intel Mac; how the swap looks by hand; a host that saves the top (the playground does not yet).

## 2026-11-29: licence stated in the README

- The README now states the licence, GPL-3.0-or-later. LICENSE, every Cargo.toml and every source header already said so. No code changes.

## 2026-11-29: End rests at the end of a wrapped line

- At a soft wrap one offset is both the end of a line and the start of the next. End now puts the caret at that offset and draws it at the end of the line it was on, instead of one character short. Up and Down, and a click, keep the caret on the line they aimed at in the same way; any other move that lands on the offset draws it at the start of the next line. This uses the component library's caret affinity (R1).
- The view holds the affinity beside the selection, for as long as the selection is the one it was set with; nothing in the document model changes.
- `EditorView::head_point` gives where the caret is drawn. New test `tests/wrap.rs`; the Home and End test now expects the line's end at the wrap.
- Checked on Linux (four cores, a virtual machine): format, lint and the 72 tests pass on the default backend and on the faster one, and `cargo xtask deps` and `cargo xtask sizes` pass.

**Not checked yet:** on the Intel Mac, and by hand in the playground.

## 2026-11-29: R1 and R3 are met by the component library

- R3 (building a custom inline node from code) is met: `InlineNode::custom(MarkdownNode::new(name, data))` is public at the pinned revision, with the node's fallback text set by `MarkdownNode::text`. Mentions, dates and inline equations can be built on it.
- R1 is met in its second form: the geometry takes a caret with an affinity (`Caret`, `CaretAffinity`), and `position_for_caret` draws an upstream caret at the end of the upper line of a wrap; `caret_for_position` keeps the line that was hit. The editor does not use it yet, so End still rests one character short of a wrap. Holding an affinity on the selection's head and passing it to the geometry is editor work, now on the queue.
- Both are removed from `docs/requests.md`. No code changed.

## 2026-11-29: underlines and strikes available from the component library

- `crates/ui` now pins the component library at `9e466808`, its main later on 29 November. The faster backend's packages stay at 0.1.14, as in the library's own lock file.
- At this revision the text seam draws solid, dotted and wavy underlines and a strike over a byte range of a leaf, each in its own color (`collect_leaf_geometry_with_lines`). R2 is met and removed from `docs/requests.md`. The editor does not draw any yet: spell-check, suggestions and comments are not built.
- V1 is met in Isonomic Views (isonomic-org/isonomic-views#26): a view can hold a `<Slot name="..." />` that the host grants and draws. It is removed from `docs/requests.md`; the editor does not use slots yet.
- No code in this repository had to change.
- Checked on Linux (four cores, a virtual machine): format, lint and the 71 tests pass on the default backend and on the faster one, and `cargo xtask deps` and `cargo xtask sizes` pass.

**Not checked yet:** this revision on the Intel Mac.

## 2026-11-29: empty blocks without a stand-in character

- The component library now gives an empty text leaf one line of geometry: its bounds, its line height and a caret at index 0. The editor used to draw a zero-width space in every empty text block to get that line; it no longer does, so an empty block holds nothing that is not in the document. This was request R7, now removed from `docs/requests.md`.
- A new test (`tests/empty.rs`) takes an empty block through all nine text types, from text to code, and checks for each that it has a line, that nothing is drawn in it, that a click on it puts the caret at its start, that there is no hidden character to step over, and that typing in it saves only what was typed. Both backends, Linux. The screenshot frames are identical to the pixel.
- S1 is filed as isonomic-org/isonomic-sdk#71 and V1 as isonomic-org/isonomic-views#23.

**Not checked:** whether the old stand-in character ever reached the clipboard or a saved document; no test found it doing so.

## 2026-11-29: the component library at its current main

- `crates/ui` now pins the component library at `51d6a592`, its main on 29 November, in place of `834fc6a5`. The faster backend's packages stay at 0.1.14, the version the library's own lock file holds at that revision. No code in this repository had to change.
- Checked on Linux (four cores, a virtual machine): format, lint and the 70 tests pass on the default backend and on the faster one, and `cargo xtask deps` and `cargo xtask sizes` pass. The screenshot example's two frames (`docs/images/editor.png`, `editor-menu.png`) are identical to the pixel with the old ones.

**Not checked yet:** this revision on the Intel Mac, and timings at it. Whether the library's newer text seam closes any of the requests in `docs/requests.md` is being checked one request at a time; each one that is closed removes its workaround and its entry in its own pull request.

## 2026-11-26: measured on the Intel Mac

macOS 15.7 on a 2.6 GHz six-core Intel laptop, release build. The machine was busy throughout (load average 7 to 23), so the timings are indicative.

- All 70 tests pass there, on the default backend and on the faster one.
- `frames`, 10,000 blocks, three runs:

| | time | budget |
|---|---|---|
| Typing, one character a frame | 2.74 to 2.77 ms | keystroke to frame under 8 ms at the 95th percentile, at 5,000 blocks |
| Moving the caret a block a frame | 2.83 to 2.90 ms | |
| Open saved bytes to the first frame | 245 to 258 ms: 241 to 254 ms reading in the background, 4 ms drawing | under 150 ms, off the main thread |
| Read the same document from Markdown and save it | 0.87 to 0.89 s | none |

**Typing is inside its budget. Opening is off the drawing thread, which it holds for one 4 ms frame, and is still over its budget: about 250 ms against 150 ms.** This machine reads the saved bytes more slowly than the Linux one (about 250 ms against 180 ms). What would close the gap is unchanged: showing the first screen from the blocks at the top while the rest are read.

**Not measured:** a quiet machine, the renderer's own time, a real display. Nobody has used the playground by hand on the Mac, where find, links and the block keys are new since the last time it was opened there.

## 2026-11-26: keys for whole blocks

- Option-Shift-Up and Option-Shift-Down move the selected blocks, with what is nested in them, among their siblings. Command-Option-0 to 8 turn them into text, a heading of level 1 to 3, a to-do, a bulleted or numbered item, a quote or code (`docs/keys.md`). The commands were already in the headless half; the view now answers them, as actions a host can also put in a menu.
- A test moves a block to both ends and a nested list past its neighbor, undoes, and takes one block through every type and back to text with its text and caret kept. Both backends.

## 2026-11-26: links

- Command-K opens a bar that asks where the selected text should point. With a caret it takes the link the caret is in, showing its address, or else the word under the caret. Enter sets the link, an empty address removes it, Escape leaves things as they were, and the change is one undo step (`docs/keys.md`).
- **A plain click on a link used to open it,** whatever it pointed at: the text seam opens links itself unless it is told otherwise. A click now only places the caret. Command-click opens the link, and only if it is a web or mail address; a bare domain is opened as a web address, and `file:`, `javascript:` and the like are not opened at all. `editor_gpui::openable` is the rule.
- Tests: the bar links a word, changes the address, cancels, links a selection, undoes and unlinks; a click without the modifier opens nothing, with it opens a web address and not a script address. Both backends.

Not built: showing a link's address when the pointer rests on it, and pasting an address over a selection to link it.

## 2026-11-26: find

- Command-F opens a search bar over the top right of the text. Typing looks for the text in every block, ignoring case, selects the first match at or after the selection and brings it into view; Enter and Command-G go on, Shift-Enter and Command-Shift-G go back, round at the ends; Escape closes it. The bar shows "2 of 5", and every match is shaded while it is open (`docs/keys.md`).
- The search itself is a pure function, `editor_commands::find_text`. A match stays inside one block, matches do not overlap, and both ends are grapheme boundaries, so a letter is not matched apart from a combining mark that follows it.
- The bar sits beside the text in the view, not inside it, so keys typed in it are not also the editor's. A test types, steps, presses the editor's own shortcuts in the bar and checks the document is untouched; another edits with the search open and sees the matches counted again. Both run on both backends.
- Tried in a real window on Linux: the bar opens, counts, and the match is selected and in view. Not tried on the Mac.

Not built: replace, whole-word and exact-case options.

## 2026-11-26: opening a saved document, off the drawing thread

- `EditorState::save` gives the document and its history as bytes. `EditorState::open` reads them back on the calling thread, and `EditorState::load` reads them in the background and hands the state over when it is whole, so a window that is already showing does not stop while a long document opens.
- Empty, truncated, corrupted and unrelated bytes are refused with an error by both.
- `frames` now measures what the budget is about, opening saved bytes. It had been timing a Markdown import, which is slower and a different thing. On the two-core Linux machine, 10,000 blocks, three runs:

| | time | budget |
|---|---|---|
| Open saved bytes to the first frame | 185 ms: 177 ms reading in the background, 8 ms drawing | under 150 ms, off the main thread |
| Read the same document from Markdown and save it | 0.56 to 0.60 s | none |

**Opening no longer holds the drawing thread: it takes one 8 ms frame of it. It is still over its budget, by about a quarter on this machine.** Nearly all of the reading is the replication library decoding two stored objects for each block the first time they are read (about 105 ms), and building the tree's order (about 45 ms); the editor's own part of it is a few milliseconds. `docs/spec/view.md` had "41 ms" for the store alone and "463 ms" for 50,000 blocks; the store's `bench` gave 168 ms and 1.7 s today.
- The store now reads the blocks' stored objects in the order the library keeps them and puts the snapshot together in document order afterwards. A long document read in document order made the library decode the same compressed stretches repeatedly. `bench` after the change: 148 ms at 10,000 blocks and 1.3 s at 49,000, about half of the second being the library building the order of a tree with that many siblings. The table in the specification has these numbers, and marks the 50,000-block budget (under 1 s) as missed.

What would close the gap is showing the first screen from the blocks at the top while the rest are read. It is not built. Not measured on the Mac.

## 2026-11-26: builds on the optional faster backend

- `editor-gpui` has a `fast` feature that builds the view on the component library's optional faster backend. It is off by default, and a host turns it on for its whole build or not at all, so the grid has the same feature.
- All 61 tests pass on both backends. The shared CI job builds with every feature, which is the faster backend; the headless job builds the default one, so every pull request is checked on both.
- The lock file holds the faster backend's packages at the version the component library was built against. Later versions add a blanket implementation the library does not compile with at its pinned revision.
- `frames` on the two-core Linux machine, 10,000 blocks: typing is 2.7 ms a frame on either backend, and moving the caret 2.9 ms on the default and 2.6 ms on the faster one. The editor draws about twenty rows a frame, so there is little for a faster painter to save. Not measured on the Mac.

Earlier entries: [`status-2026-11-25.md`](status-2026-11-25.md).
