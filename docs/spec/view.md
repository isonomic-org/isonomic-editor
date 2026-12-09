# Isonomic Editor: Rendering, input and chrome

## B9. Rendering

**The text seam, as it is today** (Isonomic UI, `text::editor_host`).

- **In.** One node per text block (paragraph, heading or code block) carrying a host-chosen 64-bit leaf key; marks for bold, italic, underline, strikethrough, inline code, highlight color and link; foreground color ranges per leaf; background ranges per leaf for selection and decorations; a render context (style, code highlighter, image resolver, link handler); rendering under a stable host identity, which we set to the block ID.
- **Out.** For each keyed leaf laid out in the frame: bounds, line height, caret height, byte index for a point, position for a byte index, a caret for a point and a position for a caret with soft-wrap affinity, and the inline atom under a point. Indices are UTF-8 bytes; each inline atom counts as one placeholder character.
- **Not provided,** by its own statement: visual caret navigation, pagination, accessibility, native input. Those are the host's.

**Requests to Isonomic UI,** filed at M0, all additive. Nothing is patched locally. R1 (met as a caret affinity rather than a list of lines), R2 and R3 are met by the component library; R4 to R6 are open.

| | Request | Needed for |
|---|---|---|
| R1 | The visual lines of a leaf (start and end byte of each) | Up, down, Home and End without probing points |
| R2 | Decoration styles beyond a background: wavy, dotted and solid underline, strike | Spell-check, suggestions, comments |
| R3 | A public constructor for a custom inline node. Runs, marks, images and custom atoms can already be built in code; the custom node type has private fields | Mentions, dates, inline equations |
| R4 | Visual caret movement in bidirectional text | Right-to-left languages |
| R5 | HTML and custom flavors on the clipboard, read and write | Rich paste from and to other apps |
| R6 | Exposing a host-owned leaf's text, selection and caret to assistive technology | Screen readers |

Up, Down, Home and End aim at a point on the caret's line or the one above or below it and ask the geometry for the offset there. Where that offset is a soft wrap, the end of one line and the start of the next, the caret is drawn on the line that was aimed at, and a click does the same. Also to confirm in Spike 2: that the seam, the scrollbar interface and the grouped undo history are re-exported through the `ui` crate.

**Flat rows.** The view flattens the visible part of the tree into rows: one row per block, with its depth. A collapsed toggle hides its descendants' rows. Whether a toggle is collapsed belongs to the view, not the document: collapsing is not an edit, is not undone or synced, and every toggle starts open. Keyboard motion steps over hidden rows, and anything that puts the selection inside a collapsed toggle (find, undo, paste, a table of contents entry) opens it. Collapsing lets go of any selected block it hides. Only a block that is still a toggle hides anything: one turned into another kind, here or by another replica, shows its children and is open if turned back. Nesting is indentation plus gutter decoration: a quote bar or a callout background is drawn per row and joins across consecutive rows of the same container. Two kinds of block are *islands*: columns and tables. A column layout is a single row that lays out its own children; a table is one unit to the selection and one row of the index per table row (B38). Embeds (views, grids, canvases) are single rows hosting an element.

**Row index.** The toolkit's list state holds one balanced tree over the rows with each row's height. It answers offset to row and row to offset in O(log n), updates one row in O(log n), measures only the rows it is about to show, and keeps the scroll position as a row and a distance into it, so the first visible row stays put when heights above it settle. The view tells it which rows changed: the blocks between the longest unchanged start and end of the document order. The UI library's virtual list is not used; it takes every item size up front and rebuilds its sums on any change. Unmeasured rows use one estimated height (an estimate from text length and width is not built). Which of two blocks comes first is answered from their paths in the document, not from this tree. A tree owned by the view replaces the toolkit's only if collapsed toggles or row counts between positions need it.

**Projection cache.** The view keeps two things between frames. Each drawn block's node is cached by its block ID and revision (the revision the document stamps on a block, and on its ancestors, when anything in it changes) together with what it is drawn with: its leaf key, its place in a numbered run, its hint and the highlight colors. Width and font metrics are not part of the key: a node does not depend on them, and the list keeps each row's measured height. The rows in document order are kept too, and reused whole while no change made here added, removed or moved a block; after one that did, a change from outside the state, or a toggle collapsing or opening, they are listed again, reusing the rows under every block whose revision is unchanged. Both are kept only within one store generation (`Store::generation`), which is new for each store and after each full re-read, whose revisions start again; a store swapped in through `EditorState::store_mut` or a full re-read empties both, even with the same registry and a higher revision. A change merged from another replica keeps the generation, so a remote keystroke projects only its block. A keystroke projects one node and lists no rows; a new block lists again only under its parent. `EditorView::projection_counts` reports the work done, and `examples/projection.rs` times it at 10,000 blocks.

**Frame contract.** Handlers change the model. Render builds the rows for the visible range plus overscan and collects their geometry. Paint only reads.

**Block chrome** (bullets, checkboxes, callout frames, toggles, handles) is ordinary Isonomic UI inside the row.

**Selection painting.** Text selections are background ranges inside leaves; block selections are a halo around rows; remote carets and selections are decorations.

**Decorations** are ephemeral ranges or block marks that never enter the document: search hits, spell-check, remote presence, ghost text from an agent, comment highlights.

**Scrolling.** The owner passes the scroll handle. One scroll handle per viewport.

## B10. Input

- **Keyboard.** Platform key bindings through the UI library's key contexts; macOS first. Word and line motion and deletion match the UI library's inputs.
- **IME.** Through the framework's input handler. Composition is confined to one leaf, is one undo step, and reports bounds from leaf geometry. UTF-16 ranges are converted at this boundary only. Marked text is not typed text: no input rule fires and the insert menu does not open until it is committed (by the committing call, or by unmarking, which keeps the marked text). Marks armed for the next typed text hold for every update of the composition. The marked text is held by an anchor at its start and the text itself, so an edit from another replica before it moves it along; when the marked text itself is no longer there as it was put in (another replica changed it, or undo took it back), nothing is marked and the next update goes in at the selection. A composition right after typed text joins that run of typing in the undo history, as one more typed character would. Tested on macOS with Japanese, Chinese and Korean input methods before M1 closes.
- **Pointer.** Click, double-click (word), triple-click (block), Shift-click, drag selection across blocks with edge auto-scroll.
- **Drag and drop.** Every block, including nested and multi-selected blocks, drags by its handle. A drop indicator shows position and depth. One undo step. Escape cancels. Files dropped from outside go to `Host`. A press on a handle picks up its block, or the block selection it is in; moving a quarter of a rem makes it a drag, and letting go without moving opens the block menu instead. Over a row, the top half drops before it, the bottom half after it, or into it as its first children when it shows children or the pointer is a level further in than its text; below the last row the drop is after it, or after its top-level block when the pointer is left of its text. A place inside a dragged block, or under a parent that does not take the dragged types, shows no line and drops nothing (`editor_commands::can_drop`, `move_blocks`). The handle shows the open hand, and the closed hand while it drags.
- **Clipboard.** The framework clipboard carries text with attached metadata, images and file paths; it has no HTML flavor. Copy writes plain text in Markdown form, with the lossless typed payload attached as metadata on that text entry (IDs are regenerated on paste). Paste reads the typed payload when present, otherwise the text, detecting Markdown. Images paste as image blocks through `Host`. A paste of one text block without children goes in as text at the caret; anything more goes in as blocks: before the block the caret is in when that block has text and the caret is at its start, in place of it when it is an empty paragraph, and after it otherwise (an empty block of another type included); the caret ends at the end of the last pasted block with text. Paste-as-plain-text is a separate command. In a code block, either paste puts the text in as it is written, line breaks included; only a typed payload is still read. HTML in and out waits on R5; pasted HTML is then parsed into blocks through an allow-list.
- **Submit policy.** A compact preset can treat Enter as submit and a modified Enter as newline, for composers and comments. `SubmitPolicy::Submit` makes Enter send `EditorEvent::Submitted` and change nothing; Shift-Enter splits the block. An open insert menu still takes Enter.

## B11. Chrome

Slash menu (filterable, grouped, extensible); block handle with drag and a block menu (convert to, tunes, duplicate, delete, copy link to block); floating format toolbar on text selection; link editor popover; placeholder text on empty blocks (the paragraph's invitation, and the name of every other text type, while the caret is in it); a code block's language, from a button above its code; table grips for rows and columns; mention and page-link pickers fed by `Host`. All of it is built from Isonomic UI components and can be replaced or hidden per preset. The block menu moves with Up and Down and does a row with Enter; Option-F10 (Alt-F10 off macOS) gives the keys to the format toolbar, where Left and Right move, Enter presses and Escape gives them back.

A link to a block is `#block-` and its ID in 32 hex digits; a host that has an address for the document puts that before it. A command-click on such a link to a block of this document goes to it (`EditorState::follow_block_link`): the toggles around it open and the caret goes to its start, or the block is selected when it has no text. A link to a block that is not here is left to the host. Text colors are names the document keeps (`red`, `yellow`, `green`, `blue`, `magenta`, `cyan`), each drawn in the theme's color of that name; a name the view does not know draws as ordinary text and is kept.

**Presets.** `Document` (full page), `Compact` (comments, composers: reduced block set, submit policy, auto-grow), `ReadOnly` (selectable, no editing). `EditorState::set_preset` sets one. Compact offers the types in `COMPACT_KINDS` in the insert menu, to the turn-into keys, to input rules and to paste, shows no block handle or menu, sets `SubmitPolicy::Submit`, and is as tall as its rows, growing and shrinking with its text, where the others fill their parent and scroll. **A Compact paste may not insert blocks of types it does not offer:** before it goes in, the pasted fragment, read from Markdown, the typed payload or plain text, is held to `COMPACT_KINDS` (`editor_commands::restrict_fragment`). A block of another type that has text becomes a paragraph with its text, marks and children; one without text (a divider, a table of contents) is left out and its children take its place. Document and ReadOnly do not change what is pasted. The block menu offers to turn a block into the types of the document's own registry, not the standard set. ReadOnly refuses every edit, undo and redo, and shows no handle, menu, format toolbar or language list. A preview stays read-only under any preset.

## B15. Accessibility and languages

Accessibility in this framework is carried by elements: role, name and state. Each row is an element with a role and a name (heading with its level, list item with its position, to-do with its checked state, code, quote). Block moves and conversions are announced. Exposing the focused leaf's text, selection and caret needs R6. Right-to-left and bidirectional text are laid out by the UI library; visual caret movement needs R4. Spell-check is a decoration source supplied by the host and needs R2 for its underline. Roles and focus order start at M1; full coverage is an M6 exit criterion.

## B16. Performance budgets

Budgets are for the Intel test Mac, release build. The "measured" column is the store alone on a 2-core 2.1 GHz Linux machine; it shows how much of each budget the store uses, not that the budget is met. Two rows have now been measured whole on the Intel Mac, for the editor's share before the renderer (`docs/status.md`): typing is 2.9 ms a frame at 10,000 blocks, inside its budget; opening was first timed there as a Markdown import on the main thread, 0.77 s. Opening saved bytes now reads in the background (`EditorState::load`) and is about 250 ms to the first frame on the Intel Mac, 4 ms of it on the drawing thread (185 ms and 8 ms on the Linux machine), which is off the main thread and over its budget. **A host that also saves the document's top** (`EditorState::save_top`) shows it at once as a preview that changes nothing (`EditorState::preview`) and swaps the whole document in when it is read (`EditorView::set_state`): 5 ms to the first frame at 10,000 blocks on the Linux machine and about 8 ms on the Intel Mac, **inside the 150 ms budget**, with the swap taking 7 to 10 ms of the drawing thread later.

| Measure | Budget | Store alone, measured |
|---|---|---|
| Keystroke to frame, 5,000-block document | p95 under 8 ms | under 0.01 ms |
| Blocks re-projected per keystroke | 1 leaf (counter test) | n/a |
| Open a 10,000-block document to first frame | under 150 ms, off the main thread | 148 ms |
| Open a 50,000-block document | under 1 s, behind a skeleton | 1.3 s at 49,000 blocks, **over its budget** |
| Scroll | 60 fps, no blank frames | n/a |
| Apply a remote update of 100 operations | under 4 ms | 1.1 ms |
| Memory, 10,000 blocks, no images | under 90 MB | 21 MB after a cold open |
| Background snapshot of 10,000 blocks | under 150 ms, never on the main thread | 62 ms |

CI enforces deterministic counters (blocks projected, leaves laid out, rows measured), not timings. Timings are recorded by `cargo xtask report` and written in `docs/status.md`.
