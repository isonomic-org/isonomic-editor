# Status

Newest first.

## 2026-12-08: replacements and typed text that join the text next to them

- Replace-all works when matches touch and a replacement joins the start of the next one into one grapheme (a combining mark, a joiner, a regional indicator). Before, the earlier match's end fell inside that grapheme and the whole replace was refused. Matches that touch go in as one change only where they must; every other match is still its own change.
- Text typed, pasted or composed that joins with the text after it puts the caret past the joined grapheme, so Enter and further typing work there. A composition whose range starts or ends inside a grapheme replaces that whole grapheme and puts back the part outside the composition, so composing never doubles text.
- Converting a block and input rules share one rule for the properties a type change keeps (`retype_props`): none of the old ones.
- New tests: `editor-blocks/tests/{replace_graphemes,joining}.rs` (matches that touch, combining marks, emoji, flags, CJK and Hangul, marks, a remote edit between matches, undo and redo), unit tests in `editor-commands/src/find.rs`, two compositions in `editor-gpui/tests/view.rs`, and in `editor-blocks/tests/undo.rs` a repair after undo that keeps the redo, with redo, undo and redo again.

## 2026-12-07: undo keeps the document valid, offsets stay on graphemes

- Undo and redo end with the normalization pass, as a transaction and an import do; the repairs are no undo step. Undoing a new document's first block leaves a block to type in, and an undo or redo after a merge no longer puts a block under a parent that refuses it; it is lifted out (issue #52). What a new, read or previewed document starts with is applied with `Store::apply_unrecorded`, so undo no longer empties it. Such a change stays out of the undo history wherever it comes: run after recorded steps, the next undo still takes back the user's last step.
- Fixed: after an import that needed no repair, the next local change was not its own undo step, and undo took back the step before it. The repair origin is now set only when a repair is committed.
- Text operations refuse a range with an end inside a grapheme (a letter and its combining mark, an emoji sequence, a flag, CR LF), and `Store::anchor` gives no anchor there (issue #48). `editor_model::is_grapheme_boundary` and `grapheme_floor` are new. A caret that a change leaves inside a grapheme, as when a combining mark arrives after it from another replica, or past the end of its text, moves back to the boundary before it instead of to the start of the document.
- Replacing puts the caret past a grapheme the replacement joins with the text after it into (issue #54), and in a code block counts no atom placeholders, which plain text drops (issue #55). An input rule that turns a to-do into another list item clears its `checked` property in the same undo step (issue #44); like converting the block, it keeps none of the old block's properties, which the new kind would not read.
- Frames start the projection again after any change from outside the state, so a store swapped in whole through `store_mut` whose revisions happen to match is not drawn from kept nodes.
- A text selection whose two ends a change leaves inside graphemes moves both back to their boundaries.
- New tests: `editor-blocks/tests/undo.rs`, `editor-store/tests/{mid_grapheme,unrecorded}.rs`, new cases in `editor-blocks/tests/{replace,editing}.rs`, `editor-gpui/tests/{open,cursor}.rs`, and in `editor-gpui/tests/projection.rs` blocks moved by dragging (in the seeded sequence and between parents) and a swapped store. The specification (B5, B8, offsets) now says undo and redo normalize, starting content is no undo step, and what happens to an offset inside a grapheme.

**Not fixed yet:** the other open defects in the store (#50, #51), find (#53), inline text (#57) and the formats (#43, #45 to #47, #49, #59, #61, #63, #64, #67, #68, #70, #71). **Not built yet:** scrolling while a block drag is held. **Not checked:** on macOS.

## 2026-12-07: frames keep rows and block nodes

- A frame no longer lists every block from the document, nor builds again the node of each row it draws (`editor-gpui/src/projection.rs`). Each block's node is kept by its ID and revision, with its leaf key, its number in a run, its hint and the highlight colors; the rows in document order are reused while no change made here added, removed or moved a block, and after one are listed again reusing the rows under every block whose revision is unchanged. A change from outside the state, or a toggle collapsing or opening, lists the rows again; a full re-read of the store empties both. What is drawn does not change.
- Measured on the Linux machine at 10,000 blocks (`cargo run --release -p editor-gpui --example frames`): typing a character a frame went from 2.79 ms to 2.18 ms, and moving the caret down a row from 2.90 ms to 2.31 ms. The new `examples/projection.rs` counts the work per frame: typing projects about one node and lists no rows; Enter lists the rows once (0.7 ms at this size), again under only one parent.
- New tests: `editor-gpui/tests/projection.rs` (typing projects only the block typed in, and a frame with nothing changed projects nothing; a new block lists again only under its parent; 120 seeded edits, collapses, undos and changes from outside, after each of which the rows are the state's). The specification's projection cache said nodes were kept by width and font metrics as well; a node depends on neither, and the list keeps each row's height, so the specification is changed.

**Not built yet:** keeping the rows when a block is added or removed without listing them again; at 10,000 top-level blocks that listing is most of what Enter costs. **Not checked:** on macOS.

## 2026-12-06: tests for normalization

- New tests, no behavior or format changes, and no milestone changes state. `editor-commands/tests/normalize.rs` runs the pass on hand-built documents: an empty document, a valid one (no repairs and no ID taken), a document that ends without text, illegal children lifted in order with what they hold, a lift through several parents, unknown types, changes that name missing blocks, a document at its block limit, the deepest allowed block, and 200 seeded trees that must be valid after one pass and unchanged by a second.
- `editor-blocks/tests/normalization.rs` runs it through the store: an empty store, a valid transaction and a repeated import (no repairs), removing every block, converting a parent with undo, and two replicas that edit concurrently (a child added under a parent that stops taking children, both ending or emptying the document, a removed last block that the other side types in, a move into a removed parent, blocks moved into each other, an update from a replica that makes no repairs). Each pair must settle in a bounded number of exchanges on the same valid document.

**Known defect:** undo and redo do not run normalization, so undoing a new document's first block leaves it empty, and an undo or redo after a merge can put a block under a parent that refuses it (issue #52).

## 2026-12-06: wording in the documents

- The plan, the formats section and two status headings are reworded. No behavior or format changes, and no milestone changes state.

## 2026-12-04: dragging blocks by the handle, following a link to a block, a Compact paste, the block menu's registry

- Blocks drag by their handle. A press picks up the block, or the block selection it is among; past a quarter of a rem it is a drag, and a line in the theme's primary color shows where it would go: before a row (its top half), after it (its bottom half), or into it as its first children (a row that shows children, or the pointer a level further in than its text). Letting go moves them, with what is nested in them, as one undo step; Escape puts them back; a place inside a dragged block or under a parent that does not take them shows no line. A press without a drag opens the block menu, which used to open on the press. Headless: `editor_commands::DropPlace`, `can_drop`, `move_blocks`.
- The handle shows the open hand at rest and the closed hand while it drags (the component library's `grabbable`), and the text area shows the closed hand while blocks are dragged over it. Hover and press keep the library's wash.
- A command-click on a link to a block of this document goes to it: the toggles around it open and the caret goes to its start, or a block with no text is selected (`EditorState::follow_block_link`, `editor_gpui::linked_block`). Any other link opens as before.
- **Decided: a Compact paste may not insert blocks of types Compact does not offer.** The fragment, from Markdown, the typed payload or plain text, is held to `COMPACT_KINDS` first (`editor_commands::restrict_fragment`): a block of another type with text becomes a paragraph with its text, marks and children; one with no text (a divider, a table of contents) is left out and its children take its place. Document and ReadOnly paste what they are given. The specification said paste keeps its types; the specification is changed (B11).
- The block menu's rows came from the standard registry. `block_menu_rows` and `turn_into_entries` now take the document's own registry, and offer only the types it knows that hold text.
- New tests: `editor-blocks/tests/drop.rs` (dropping, refused drops, one undo step, restricted fragments); `editor-gpui/tests/drag.rs`, and new cases in `block_menu.rs` (the document's registry, following a link) and `presets.rs` (a Compact paste, from Markdown and from the payload). Both backends, Linux.

**Not built yet:** scrolling while a block drag is held past the top or bottom, dropping files from outside, tunes, Compact growing with its text. **Not checked:** any of this by hand or on macOS.

## 2026-12-04: shrinking block selections, hints in every empty block, presets, a code block's language

- Shift with Up or Down now moves a block selection's far end from an anchor that stays, over the rows drawn: back towards the anchor it shrinks, past it it grows the other way. `editor_commands::step_blocks` takes and gives a `BlockRange`, which the view keeps while it still gives the selection. A selection whose first block is hidden steps from its first block drawn; with none drawn nothing moves.
- An empty heading, list item, to-do, quote, callout or toggle with the caret in it shows its type's name, as an empty paragraph shows its invitation (`editor_gpui::hint_for`). The hint is drawn muted and is not in the document.
- Presets: `EditorState::set_preset` with `Preset::Document`, `Compact` or `ReadOnly`. Compact offers `COMPACT_KINDS` (text, lists, to-do, quote, code) in the insert menu, the turn-into keys and the input rules, hides the block handle and menu, and makes Enter submit. ReadOnly refuses edits, undo and redo and hides the handle, the menus, the format toolbar and the language list. A preview stays read-only under any preset.
- A code block has a button above its code that says its language and opens a list of languages; choosing one sets it as one undo step and closes the list, as do a second press and Escape. Headless: `editor_commands::set_prop`, which takes only a property the block's type declares, of its type. The button and each language show the pointing hand and take the library's hover and press wash; the chosen one is marked.
- New tests: `editor-blocks/tests/block_selection.rs` (shrinking, a hidden first block), `tier_two.rs` (`set_prop`); `editor-gpui/tests/keyboard.rs` (shrinking from the keys), `empty.rs` (the hints), `presets.rs`, `code_language.rs`. Both backends, Linux.
- The specification says how Shift steps a block selection (model), what each preset does and the hints and language button (view). The specification's auto-grow for Compact is not built.

**Not built yet:** Compact growing with its text, holding a paste to Compact's types, coloring code by its language. **Not checked:** any of this by hand or on macOS.

## 2026-12-04: fixes to toggles and the table of contents

- A collapsed toggle turned into another kind (block menu, undo or a remote change) no longer hides its children. Only a block that is still a toggle hides rows, and after every edit and refresh the view forgets collapsed IDs that are no longer toggles, so one turned back starts open (`editor-gpui/tests/tier_two.rs`).
- Collapsing a toggle lets go of every selected block it hides, not only when the first one is inside; with none left, the caret goes to the end of the toggle's text.
- `go_to_block` now opens the toggles around the heading itself, as its comment says, and a test presses a table of contents entry for a heading inside a collapsed toggle.
- The plain text reader has its own tests in `editor-formats/tests/plain.rs`: one paragraph a line with no Markdown read, atoms dropped, and lines the text and block limits refuse left out.
- The table of contents indents its entries with the spacing scale (`ml_4`, `ml_8`) instead of a raw size in rems.
- The specification (B9, flat rows) now says what collapsing does to a block selection and to a toggle turned into another kind.

## 2026-12-04: callout, toggle, table of contents, the typed payload, block selections and the keys in the menus

Fixed:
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

## 2026-12-04: fixes to replace; text color, copy link, delete to the line's edge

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

Earlier entries: [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).
