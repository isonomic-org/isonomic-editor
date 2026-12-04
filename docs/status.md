# Status

Newest first.

## 2026-12-04: review of prop migration and media

- **Changed: each stored prop says the version and type it was written at** (`editor-store/src/migrate.rs`). A type at version 1 keeps `p:<name>` as before; a later version keeps `v:<version>:<length>:<type>:<name>`, plus `s:version` and `s:schema` naming what the props were last all written at. Documents written by the previous build, with `s:version` alone, read as before. Specification (`docs/spec/model.md`, prop migration) updated to match.
- A change of type no longer compares the old type's stored version with the new type's. It writes no props; the new type reads props from another type as its version 1 and migrates them, and changing back reads them as they were.
- A prop an older replica set while a newer one rewrote the block at a later version is migrated on its own when merged, so `color` no longer shows next to `tone`.
- A file the host finishes keeping after the editor turned read-only or Compact makes no block; `EditorEvent::FileUnused` hands it back. `EditorState::insert_file` makes nothing then either.
- New tests: in `editor-store/tests/migration.rs`, a type change across types and versions, changing type and back, inserting at a type's version and reading it under a later one, the merge in both outcomes, and props all removed at a later version; in `editor-gpui/tests/media.rs`, a file kept after the editor changed.

## 2026-12-04: the host, images, files and bookmarks, HTML import, history, prop migration, scrolling a block drag

Review of the push before this one:
- A read-only editor neither submits nor splits on Enter, whatever the submit policy (`EditorState::enter`).
- In a code block Enter adds a line under the Submit policy too; only Enter in rich text submits.
- The tour (`corpus/tour.md`) has a table of contents, a callout and a toggle heading, and its JSON, HTML and text goldens are regenerated.
- A held paste is reported, not dropped in silence: `editor_commands::restrict_fragment` returns a `Restricted` with the types it left out and the types it made paragraphs, and the state sends `EditorEvent::PasteHeld(PasteNotice::Held { .. })`. A paste over the paste limit sends `PasteNotice::TooLarge`.

New:
- A block drag held within a line and a half of the top or bottom of the rows, or past them, scrolls that way, up to six lines a frame, and the drop line follows the rows now in view. Letting go or Escape stops it.
- `editor_gpui::Host`: `resolve_image`, `store_file` and `open_link`, each with a default, and `NoHost`. `EditorState::set_host` sets one. Links opened from the text go through it.
- Image, file and bookmark blocks (no text, in no menu). An image is the host's picture or a placeholder; a file and a bookmark are cards that show the pointing hand, take the hover and press wash, and open through the host. Files dropped from outside and images or files pasted go to the host in order and become blocks; a refusal sends `EditorEvent::FileRefused`. A web address pasted into an empty paragraph of a full page becomes a bookmark, one undo step. **Decided:** the specification (B11) now says so.
- A callout's icon is a button that opens a list of ten icons; choosing one is one undo step; a second press or Escape closes it; read-only shows only the icon.
- `editor_formats::from_html` reads HTML through an allow-list (`html_tokens.rs`, `html_tags.rs`, `html_in.rs`). The export now writes `<br>` for line breaks in text, the code language as a class, `<aside>` for a callout, `<details>` for a toggle, media blocks as `<img>` and links, a `<div>` for an unknown block with children, and no table of contents; it wrote nested `<p>` before. The tour reads back from its HTML.
- `editor-store`: `Store::checkpoint`, `checkout` (read-only, the live store untouched), `diff`, `compact` and `export_compacted`. Compaction clears undo.
- Prop migration: `BlockSchema::migrated(version, f)`. The store keeps the version props were written at under a prefixed key on the block's map and migrates older props when it reads them, without writing back; an edit of the block's props or type writes them migrated. Blocks at version 1 are written as before.
- New tests: `editor-store/tests/history.rs`, `migration.rs`; `editor-formats/tests/html_in.rs`; `editor-gpui/tests/media.rs`, `callout.rs`, and new cases in `drag.rs`, `submit.rs`, `presets.rs` and `editor-blocks/tests/drop.rs`. Both backends, Linux.

**Not built yet:** mentions and embeds in `Host`, a line while files are dragged over, image sizes and captions, bookmark previews, the prop version in JSON and Markdown, versioned tunes. **Not checked:** any of this by hand or on macOS. The test platform does not report the cursor an element sets, so the pointing hand on the new cards and icon buttons comes from the library's helper and is not asserted.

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

Earlier entries: [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).
