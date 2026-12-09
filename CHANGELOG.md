# Changelog

Newest first. Versions follow semantic versioning from 1.0.0; the stable surface is what the `isonomic-editor` crate names (see `docs/api.md`).

## Unreleased

### Changed

- A block whose type the document's registry does not know is drawn as one row that names its type, with the first line of its text, instead of as editable text. It is selected, moved, copied, pasted, duplicated and deleted as a block; it is no longer typed into, turned into another type or matched by find and replace, and its data (properties, tunes, text, marks, atoms, children) is kept as it came. Its children stay editable. Apps on 1.0 that showed such blocks as text now see them as non-editable rows; `Command::ReplaceText` into one does nothing. A paragraph follows one that ends a document. New in `editor-model`: `Registry::edits_text`, `Document::edits_text`, `Document::editable`.

### Added

- While blocks dragged by their handle are held past the top or the bottom of the editor, the rows scroll, faster the further out the pointer is, and the line that shows where they would go follows the row at the edge.
- Tunes in the block menu: a row of swatches sets a block's background to one of six theme colors or clears it (`editor_blocks::BACKGROUND_TUNE`, `editor_commands::set_tune`); the row is drawn in that color. Canonical JSON keeps it; Markdown and HTML drop it.
- A Compact editor is as tall as its text, growing and shrinking with it, instead of filling its parent (`EditorState::grows`); a host holds it to a height by putting it in a parent that scrolls. `EditorView::rows_bounds` tells where the rows were laid out.
- In `editor-model`: the rule for block type names (`names`, B23), rules on declared properties (`PropRule`, `PropDef::fits`), checked registration (`Registry::register` returns a `RegisterError` naming the first fault, and a refused type changes nothing), and total reads of properties (`Document::block_ref`, `BlockRef::prop`: a stored value that does not fit reads as the default). The first step of the extension API (B31).
- `editor_blocks::Specs`: the standard block set and an app's own specs, checked when made (an app type is named `namespace.name`, registered once, with menu entries only for itself; `RegisterError::Menu`), giving the registry and the insert menu. `EditorState::new_with`, `from_markdown_with`, `open_with`, `load_with`, `preview_with` and `over_with` make an editor of those types; its insert menu and turn-into rows offer them (`turn_into_entries_of`). Extension API step 4, its headless and view half.
- `isonomic-editor`, behind the `extend-preview` feature: `extend::Extensions` (built with `Extensions::new().block(spec).build()`, which names the first fault) and `Options::extensions`, so an app gives its own block types to an editor; the insert menu and turn-into rows offer them and a load keeps them. The second half of step 4 of the extension API.
- Checked writes (extension API, step 2 of B31, first half): an edit made here that sets a declared property of a registered type to a value that does not fit its definition is refused whole with `ModelError::Unfit`, and of the editor's own `$` keys only `$version`, at the type's registered version, may be set (`VERSION_KEY`). Blocks inserted as a paste does, imports and updates from other replicas keep such a value; it reads as the default.
- Block type versions (extension API, step 2, second half): `BlockSpec::migrate`, which `editor_blocks::Specs` hands to the registry for a type past version 1 (`Registry::set_migrate`, `Migrate`). A block whose `$version` is older reads through it (`Document::migrated`, `BlockRef::prop`) and is never written back on load; `Document::upgrade_ops` gives the changed keys and `$version`, which `set_prop` and `set_tune` write with the first edit. A newer block, or a migration that panics, reads as stored. Blocks made or retyped here record their type's version. In the extension preview, `BlockRef::prop` now borrows from the `BlockRef` rather than the document.
- Behind `extend-preview`: block views for an app's types without text. `ExtensionsBuilder::block_with_view(spec, view)` gives a type an `extend::BlockView`, which draws the block from a read-only `BlockCx` (block, properties, document, selection, focus, mode, theme, depth, per-block state) and edits it only through a `BlockHandle` (`set_prop`, `clear_prop`, `select`, `focus_editor`), one undo step per edit. Every call is timed by a clock (`ExtensionsBuilder::clock`, `ManualClock` for tests) and guarded: a panic draws that block as an unknown block until it changes, and three panics, or calls over 50 ms in three frames in a row, suspend the type until `Editor::resume` (`keep_slow_views` keeps slow ones). `Editor::faults`, `Editor::is_suspended` and `Change::Faulted` report faults once per type and kind. Step 5 of the extension API; `examples/embed` shows a rating block.
- A block written by a newer version of its type than the app registers is not edited here (B28): a local change of its type, properties, tunes or text is refused with the new `ModelError::Newer`; it still moves, copies and is removed. `ModelError` is now `#[non_exhaustive]`.
- Behind `extend-preview`: views for an app's types with text (extension API step 6). A view places the element of the block's text, `BlockCx::text`, anywhere in what it draws, and the editor edits it as any text: caret, selection, input methods, marks, undo, paste. Text the view does not place is drawn under its element. `BlockSelection::Text` tells a view where the selection is in its text; `BlockView::hint` is what an empty block says; `BlockView::frame` draws a bar or a fill across the block and its children's rows (`Frame`). A view of a type with text that panics leaves the block drawn as its text alone. `BlockSchema::enter` and `Enter` say what Enter does in the type's text (`Registry::enter`); the standard types keep what they do.
- Behind `extend-preview`: an app's commands (extension API step 7, first part). `BlockCommand` is a pure function from a `CommandCx` (snapshot, selection, target block, new IDs) and plain-data arguments to an `Edit`, a builder over the document's primitive operations and the selection to show. `ExtensionsBuilder::command` adds one, named by the rule for type names; `Command::Custom { name, args }` runs it on the selection, with `CommandArgs` holding the value as canonical JSON. `BlockHandle::run` runs one on the handle's block and `BlockHandle::edit` applies an edit made from the snapshot. Each is one undo step; a command that panics, makes no edit, is not registered or is given arguments past 64 KiB or 64 levels changes nothing. `ExtensionsBuilder::build` now returns `ExtendError` (`Block` or `Command`) instead of `RegisterError`.

### Fixed

- The Markdown reader takes a tab before a list marker as indent to the next multiple of four columns, so list items indented with tabs nest as items indented with spaces do, instead of reading as a paragraph (#184).
- Blocks carried in a Markdown fence read back as blocks also when they nest deeply and hold values as deep as the limit allows: the fence is read under the same limits on nesting as the canonical JSON reader, instead of a fixed one that turned such a fence into a code block (#183).
- Code spans bind before bold, italic, strikethrough, underline and highlight in Markdown: a delimiter inside code that sits in such a mark is code and no longer closes the mark early, and asterisks in code no longer count when a run of three closes bold and italic together (#185). A link address that holds a backtick is written in angle brackets with the backtick escaped, so it starts no code span.

## 1.0.0-rc.5, 2026-12-09

Fifth release candidate: Markdown keeps empty paragraphs, line breaks, dividers in every form, code spans with backticks, emphasis runs and link addresses through writing and reading; paste into a code block goes in as written; HTML export writes line breaks, and links whose `http`, `https` or `mailto` scheme is in any case; deeply nested values from other replicas are handled with bounded recursion.

### Fixed

- Deeply nested values from other replicas or loaded bytes are handled without unbounded recursion: a property, tune or atom attribute value is read at most 256 levels deep, and one nested deeper is left out with its block kept and flagged, as for any value past the nesting limit. A store holds `Limits::value_depth` to at most 255.
- The Markdown reader, and so Markdown paste, keeps list items nested past the depth limit: they go in at the deepest level allowed, after the items already there, instead of being dropped (#157).
- The Markdown reader reads `----`, `****`, `- - -` and `* * *` as dividers, as it read `---`, `***` and `___` (#156), and a divider line right after a paragraph line comes after that paragraph instead of before it (#144).
- The Markdown reader treats a non-breaking space at the start of a line as text, so a heading, quote, fence or divider marker after it is text, as a list marker already was (#150); a line that starts with `#` but is not a heading (`#Tag`) continues the paragraph above it (#153).
- Empty paragraphs survive Markdown: the writer writes one as a line `&nbsp;` and the reader reads that line as an empty paragraph (#145). An empty paragraph after text at the end of a document is written too; the one normalization puts back at the end (as the only block, or after a block with no text, such as a divider) is left out, since reading puts it back.
- HTML export writes a line break inside block text as `<br>` (#154), and writes a link whose scheme is `https`, `http` or `mailto` in any case as a link instead of text (#159).
- Text pasted into a code block, as Markdown or as plain text, goes in as it is written, line breaks included, instead of being read as Markdown or split into paragraphs (#151).
- A Markdown link address keeps `%29` as written instead of reading it as `)` (#152), and an address with a space, a parenthesis, an angle bracket or a backslash is written in angle brackets (`[a](<https://example.com/a b>)`), which reads back to the same address (#155). A link written by an earlier version whose address ends in a backslash now reads as text, since `\)` is an escape.
- Code-marked text that holds a backtick is written to Markdown between a longer run of backticks (``` ``a`b`` ```) and reads back the same, instead of the backtick turning into `'` (#158); a lone pair of backticks in Markdown stays as text instead of disappearing (#149).
- Markdown `**bold *both***` reads as bold text ending in bold italic instead of leaving a stray `*` (#147), and underscores inside a word (`snake_case_name`) stay as text instead of making part of it italic (#148). Italic next to bold inside a word is written so that it reads back the same.
- A line break inside a paragraph is written to Markdown as a backslash at the end of the line and reads back as a line break instead of a space; a line ending in two spaces reads as one too (#146).

## 1.0.0-rc.4, 2026-12-09

Fourth release candidate: defects in the store, the model, the formats and find that reach the embedding surface are fixed. Property values nest at most 64 levels, anchors always land on a grapheme boundary and travel to other replicas as bytes through the store, and Markdown and plain text can be read under the caller's limits.

### Added

- `Store::open_with_limits` in `editor-store` opens saved bytes under given limits; `Store::open` keeps the defaults (#133).
- Fixture replay tests: small input files with expected outputs under `corpus/fixtures/` for the Markdown reader and writer, paste, input rules and HTML export, updated with `UPDATE_GOLDEN=1`, with open defects listed by issue (#76).
- `Changes::text` in the store's change summary: for each block whose text changed, one span of its new text that covers the change, for transactions, undo, redo and merges (#162). Not exposed by the `isonomic-editor` crate yet.
- `Anchor::encode` and `Store::decode_anchor`: a versioned byte form of an anchor, so carets and selection ends can be sent to another replica and resolved there (#163).
- `editor_formats::from_markdown_with_limits` and `from_plain_text_with_limits` read under the caller's `Limits`, refuse input past `paste_bytes`, and return an `Imported` that names the blocks cut to the text limit (BUG-18).

### Fixed

- A property, tune or atom attribute value nests at most 64 levels (`Limits::value_depth`). An edit that would hold a deeper value is refused with `ModelError::Limit("value nesting")`; on load, remote update and import such a value is left out, the block and all its text are kept, and `Document::over_limit` flags the block. Every document the model holds is written to canonical JSON that reads back under the same limits, at up to 128 block levels (#45). `Limits` has a new field, so a `Limits { .. }` literal without `..Limits::default()` needs `value_depth`; readers that take in blocks from elsewhere can use the new `Document::import`.
- An anchor resolves to the start of a grapheme when a remote edit joined the text around it into one, instead of to an offset inside it; a decoded anchor whose position marker now falls inside a grapheme is moved the same way instead of refused (#167).
- A local edit that removes or moves blocks brings in at once a block left out for the limit on blocks or depth that now fits, as a fresh load of the same bytes would (#127).
- Recording an undo step takes the same work however long the history is; it used to add up the whole history each time (#135).
- `InlineText::from_runs` refuses runs whose lengths overflow instead of panicking in a debug build or accepting runs that do not cover the text in a release build (#57).
- Find matches a word-final sigma whatever its case: a search for `οδος` finds `ΟΔΟΣ`, and the other way round (#53).
- Text operations and `Store::anchor` refuse offsets inside a grapheme cluster; commands given such a selection by an input method replace just the selected part, and Enter inside a grapheme splits after it (#48).
- HTML export writes a heading level below 1 as `<h1>` (#43), an inline atom with its label (#46), and a paragraph, callout, toggle or other block that has children as a `<div>` holding the block's element and then its children, so no block is nested inside a `<p>` (#47).
- A bold, italic, strikethrough or underlined stretch that starts or ends on a space is written to Markdown with the space outside its delimiters (`a **b**`), so it reads back as the mark instead of literal delimiters; the space itself reads back unmarked (#128).
- Reading canonical JSON with many marks or atoms on one block takes time about linear in their number instead of growing with its square (#49).
- A canonical document written under a depth limit above about 62 reads back; the reader takes the nesting such a document needs, up to 128 block levels (#45).

## 1.0.0-rc.3, 2026-12-09

Third release candidate: the defects of medium severity in sync, paste and import that reach the embedding surface are fixed, and the Markdown reader and writer keep what they write.

### Fixed

- Reading Markdown with a tagged fenced block whose ID the ID source produces later no longer drops a later block (#67).
- A tagged fenced block in Markdown whose body is not a readable block is kept as a code block instead of being dropped (#70).
- The Markdown reader keeps the first characters of code lines indented less than their fence (#68).
- Reading Markdown with many delimiters that have no partner takes time about linear in its length instead of growing with its square (#71).
- A Markdown or plain-text paragraph longer than the text limit (1 MiB) is cut to the limit, on a grapheme boundary, instead of dropped (#92).
- Text that is both bold and italic, italic inside bold, bold inside italic, or italic next to bold keeps its text and marks when written to Markdown and read back; it used to come back with literal asterisks and marks lost or moved, more with each round trip (#59).
- An empty heading, and an empty bulleted, numbered or to-do item at the end of a document, read back from Markdown with their type instead of as a paragraph of marker characters: the reader takes a marker with nothing after it (`##`, `-`, `2.`, `- [ ]`) as an empty block of that type (#63, #64).
- A paragraph whose text starts with a block marker (`- `, `+ `, `1. `, `# `, `> `, `---`) is written to Markdown with the marker escaped, so it reads back as a paragraph with the same text instead of a list item, heading, quote or divider (#61).
- A block another replica takes past a limit on text, marks or properties is held as that replica holds it, so all replicas show the same text; `Document::over_limit` names the limit, edits here cannot grow it, and past four times the limit it is left out until cut down (#50).
- An edit from another replica to a block left out for the limit on blocks or depth no longer reads the whole document again; it changes nothing here until the block fits (#90). A block inserted after a block that is left out lands where it was put (#51).
- A nested paste that would go past the depth limit goes in, with the blocks past the limit lifted to the deepest level allowed; it used to be dropped whole (#94).
- Copying or duplicating a block selection that names a block and one of its children copies the block once, with the child under it; it used to do nothing (#93).

## 1.0.0-rc.2, 2026-12-09

Second release candidate: the defects found in 1.0.0-rc.1 of high severity and in the window are fixed, and hosts resolve a working set of dependencies without the editor's lock file.

### Changed

- The move-up and move-down keys move every selected block, keeping their order, as one undo step; they used to move only the first.

### Fixed

- While a search is open, the format toolbar no longer opens over the search field for the match the search selected (#95).
- Undo and redo of a structural change, and imports of remote changes, follow the changes block by block instead of reading the whole document again (#89). Edits made on this replica count the bytes of a block's properties and tunes and are refused past the limit, and a block from elsewhere past a limit is held as the replica holds it, up to a ceiling (#91).
- When another replica splits the block the caret is in, before the caret, the caret follows its text into the new block (#96).
- Blocks pasted with the caret at the start of a block go in before it, so blocks cut and pasted at the start of the block that follows go back where they were (#97).
- A host that adds the editor without the editor's lock file resolves replication crates that build: `editor-store` pins their versions. `docs/integration.md` says how an app that takes the component library by path links one copy of it.
- A transaction applied by the app that changes nothing no longer records an undo step, and a refused transaction no longer takes back part of the edit before it (#87, #88).
- A replica that reopens or imports its own saved bytes no longer hands out the ID of a block it deleted (#86).
- Replace-all with thousands of matches in one block, many mark changes in one transaction, and commands on a selection of tens of thousands of blocks take time about linear in their size instead of seconds (#84, #85). Replace-all still makes one edit per match, so edits another replica makes between matches at the same time are kept.

## 1.0.0-rc.1, 2026-12-08

First release candidate of the embedding surface.

### Added

- `isonomic-editor`, one crate for apps to embed the editor. An `Editor` handle is made empty, from Markdown or from saved bytes, and gives its element to put in a window. It saves and loads bytes; exchanges a `Version` and updates with other replicas (`version`, `updates_since`, `apply_update`); sends `Change`s to subscribers (`Edited`, `Merged`, `Loaded`, `Selection`, `Submitted`); runs `Command`s (text, newline, deletion, indentation, marks, to-dos, replacing a range of a block's text, undo, redo, select all); reads and moves the selection; switches between `Mode::Document` and `Mode::Compact` and in and out of read-only; and gives the document as Markdown, plain text, HTML or canonical JSON. `theme` switches light and dark and edits the theme the editor draws with. Every fallible call returns `isonomic_editor::Error`.
- `docs/api.md`, the guide to embedding, whose examples are compiled as tests.
- `docs/integration.md`, the checklist for an app taking the editor in: setup, loading and saving, sync, commands, events, theming, the limits in force and the known issues of this release.
- `examples/embed`, a small app over the new crate: two replicas of one document side by side that follow each other's edits, Save and Load through a file, a button that ticks the line with the caret, a read-only switch and a light or dark switch. `cargo run -p embed`.
- `EditorState::merge`, which merges another replica's updates and sends the new `EditorEvent::Merged` in place of `Edited`; `EditorState::store`, `can_redo`, and `apply`, which applies a command's transaction as one undo step and, when the transaction names no selection, keeps a text selection on the text it was on. `merge` keeps it on its text too, so text another replica puts in before the caret moves the caret on.
- `Editor::run` returns `true` when the command changed the document, `false` when it was refused or changed nothing.

### Changed

- Every crate in the workspace is at version 1.0.0-rc.1.

### Known issues

- Listed in `docs/integration.md`. The ones that put text in an unexpected place: a caret does not follow its text when another replica splits its block before it; blocks cut and pasted at the start of a block go in after it; a transaction applied by the app that changes nothing makes the next undo take back one step too many; a replica reopening its own saved bytes may give out the ID of a block it deleted.
