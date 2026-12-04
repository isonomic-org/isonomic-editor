# Status

Newest first.

## 2026-12-04: review of the toggle and table of contents work

- A collapsed toggle turned into another kind (block menu, undo or a remote change) no longer hides its children. Only a block that is still a toggle hides rows, and after every edit and refresh the view forgets collapsed IDs that are no longer toggles, so one turned back starts open (`editor-gpui/tests/tier_two.rs`).
- Collapsing a toggle lets go of every selected block it hides, not only when the first one is inside; with none left, the caret goes to the end of the toggle's text.
- `go_to_block` now opens the toggles around the heading itself, as its comment says, and a test presses a table of contents entry for a heading inside a collapsed toggle.
- The plain text reader has its own tests in `editor-formats/tests/plain.rs`: one paragraph a line with no Markdown read, atoms dropped, and lines the text and block limits refuse left out.
- The table of contents indents its entries with the spacing scale (`ml_4`, `ml_8`) instead of a raw size in rems.
- The specification (B9, flat rows) now says what collapsing does to a block selection and to a toggle turned into another kind.

## 2026-12-04: callout, toggle, table of contents, the typed payload, block selections and the keys in the menus

Review of PR #36:
- Paste as plain text is tested from the view over several lines: one paragraph a line, nothing read as Markdown or from the payload, one undo step (`editor-gpui/tests/clipboard.rs`).
- Text in two colors, or colored in part, shows no swatch as on. `editor_commands::selection_value` gives the value all of a selection shares; `EditorView::shared_color` uses it.
- Highlighting keeps named highlight colors: `editor_commands::toggle_highlight` adds the default color only where there is no highlight, and a second press takes all of them away. Named highlights draw in the theme's light color of that name.

New:
- Callout, toggle (a toggle heading is a toggle with a `level` of 1 to 3) and table of contents are standard blocks with insert-menu entries. None has a Markdown form, so each travels as a tagged fence. A callout draws on a muted background with its icon. A table of contents lists the headings (`editor_commands::outline`); pressing one puts the caret there.
- Toggles collapse with the triangle before their text or Command-Enter. Collapsing is the view's, not the document's, so it is not undone or saved. The caret steps over hidden rows, and whatever selects inside a collapsed toggle opens it. The specification now says so (B9).
- Copy and cut attach the copied blocks as canonical JSON to the Markdown text. Paste reads that typed payload when it reads, with fresh IDs, and the Markdown otherwise, so a paste keeps text color and every block type. The state's clipboard methods moved to `clipboard.rs`.
- Escape lifts a text selection to its blocks, after closing a menu or the search. Up and Down move a block selection, and Shift grows it, over the rows drawn (`editor_commands::lift_selection`, `step_blocks`).
- Up, Down and Enter move through the block menu and do a row. Option-F10 (Alt-F10 elsewhere) gives the keys to the format toolbar, and from Color to its row of swatches; Escape gives them back. A ring marks the button the keys are on, and the arrow-selected menu row is drawn as active.
- `SubmitPolicy::Submit` makes Enter send `EditorEvent::Submitted` and Shift-Enter split the block (B10).
- The new controls show the pointing hand and take the library's hover and press wash. The mark keys, Enter and the arrows moved out of `view.rs` to stay under the size limit.
- New tests: `editor-blocks/tests/marks.rs`, `tier_two.rs`, `block_selection.rs`; `editor-gpui/tests/clipboard.rs`, `tier_two.rs`, `keyboard.rs`, `submit.rs`, and new cases in `color.rs`. Both backends, Linux.

**Not built yet:** prop migration (it needs the version a block's props were written at, which the model, the store and the JSON do not yet keep), changing a callout's icon from the view, a callout's background around its children, a Compact preset. **Not checked:** any of this by hand or on macOS. The test platform does not report the cursor an element sets, so the pointing hand on the new controls comes from the library's helper and is not asserted.

## 2026-12-04: review of the replace work; text color, copy link, delete to the line's edge

- Replace all reported how many matches there were, not how many it changed. It now counts only the matches it can still replace: `editor_commands::replaceable_matches` says which, and `replace_matches` replaces exactly those (`editor-blocks/tests/replace.rs`, `editor-gpui/tests/replace.rs`).
- Enter in the replace field is now tested: it replaces the selected match, goes to the next, and keeps the keyboard in the field. `EditorView::focus_replacement` gives the field the keyboard, as a click would.
- The default highlight color is one constant, `editor_model::DEFAULT_HIGHLIGHT`, which the Markdown reader and the view both use.
- Highlight and paste as plain text are marked partial in `docs/FEATURES.md` until they are checked on macOS.
- Text color: the toolbar has a Color button that opens a row of swatches under its buttons. The first, None, takes the color away, and each of the others colors the selection, over any color it had. At a caret the color is for what is typed next. The swatches show the pointing hand and take the library's hover and press wash, and the selection's color shows as on. Colors are names drawn in the theme's colors of those names; a name the view does not know is kept and drawn as ordinary text. Headless: `editor_commands::set_color`.
- The block menu has Copy link, which puts `#block-` and the block's ID on the clipboard and changes nothing in the document (`editor_gpui::block_link`).
- Command-Backspace and Command-Delete (Control-Shift with them off macOS) delete to the start or end of the line as it is drawn, as one undo step. At the line's edge they act as Backspace and Delete.
- The specification now says what a link to a block looks like and which color names there are (B11).
- New tests: `editor-gpui/tests/color.rs`, `tests/lines.rs`, and new cases in `tests/block_menu.rs`, `tests/replace.rs` and `editor-blocks/tests/editing.rs`. Both backends, Linux.

**Not built yet:** following a link to a block, tunes, a color for the background of text. **Not checked:** any of these by hand or on macOS. The test platform does not report the cursor an element sets, so the swatches' and the Copy link row's pointing hand comes from the library's helper and is not asserted.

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

Earlier entries: [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).
