# Changelog

Newest first. Versions follow semantic versioning from 1.0.0; the stable surface is what the `isonomic-editor` crate names (see `docs/api.md`).

## Unreleased

### Added

- Markdown reads and writes tables as pipe tables, when the document's registry has a table type: in the lossless mode a table that would not read back the same is written as a tagged fence holding its canonical JSON, and in the readable mode every table is a pipe table. A pipe table past the table limits is read as code blocks of its lines. HTML export writes tables (`table`, `colgroup`, `thead`, `tbody`, with widths and alignment), and the HTML allow-list keeps exactly that markup. Plain text writes a table a row per line, cells joined by tabs. No standard block type holds a table yet.
- Canonical JSON writes and reads tables: a `table` block carries its rows, columns and cells in the reserved property `$table`, with `content: null`. Reading takes damaged values without error, passing over what it cannot read, and leaves out rows, columns and cells past the table limits. A reader without a table type keeps the block, `$table` included, and writes it back unchanged. No standard block type holds a table yet.
- A declared block's manifest can name the tunes its type takes: `"tunes": "all"` (the default), `"none"`, or a list of tune names, each once, at most 64 (`extend::MOST_ONLY_TUNES`). A misnamed or repeated name is refused as the new `ManifestError::Tune`. `extend::API_LEVEL` is 2; a manifest that gives `tunes` names level 2. The manifest format stays 1.

### Changed

- Markdown: a fenced block, code or tagged, indented under a list item is now read as the item's child, with any registry, instead of at the top level; a document that holds such Markdown now puts the block under the item, as the writer wrote it.

## 1.0.0-rc.8, 2026-12-09

Eighth release candidate: the extension API is stable and always built. Breaking for apps that turned on the `extend-preview` feature, which is gone, and for apps that build or match on the types now `#[non_exhaustive]` (see Breaking). Documents keep tables in their saved bytes and updates; no standard block type holds a table yet. Mentions, bookmarks, image and file blocks work through an app's host.

### Breaking

- The `extend-preview` cargo feature is gone: remove it from an app's manifest, where an unknown feature fails the build. What it enabled is now always there.
- For apps that used the preview: `MenuEntry`, `BlockSchema`, `PropDef`, `TuneDef`, `TuneChoice`, `InputRule` and `Fault` are `#[non_exhaustive]`; build them with their constructors and setters (`MenuEntry::new(title, keywords, kind).props(..)` is new). `PropValue`, `ContentKind`, `ChildPolicy`, `PropRule`, `PropType` and `Preset` are `#[non_exhaustive]`; a `match` on one needs a wildcard arm.
- `model::Block`, `model::Position` and `model::CellKey` are `#[non_exhaustive]`: build a position with `Position::new(block, offset)` and the new `with_affinity`, a cell key with `CellKey::new(row, column)`, and read a block's fields. Internal methods of the `model` types (`Document::new`, `apply`, `InlineText::runs`, `spans`, the table's revisions, ...) are `#[doc(hidden)]` and outside the stable surface. New: `model::TextMark` and `model::MarkKind`, both `#[non_exhaustive]`; `host::Hosted`; `CommandCx::is_known` and `schema`; `BlockSchema::version`.

### Added

- The extension API is stable: `isonomic_editor::extend` and `isonomic_editor::host`, `Options::extensions`, `Command::Custom` and `Change::Faulted` are part of the stable surface from this release and change only by addition (traits gain only methods with defaults; structs and enums grow only through constructors, setters and new cases). The guide is `docs/extending.md` with `docs/extending-more.md`; `docs/api.md` lists the stable names. Step 14 of the extension API.
- Documents keep tables in their saved bytes and updates, and merge, undo and redo table edits; a store of 1.0.0-rc.1 keeps them whole. No standard block type holds a table yet.
- Mentions and bookmarks through an app's host: typing `@` opens a menu of what `Host::search_mentions` finds for each kind (`user`, `page`, `date` and the app's, from `ExtensionsBuilder::mention_kind`), a newer query dropping the searches before it; a choice is saved as an inline atom with its label, drawn and exported as `@label` with or without a host, and a click on it calls `Host::open_mention`. The new `bookmark` block takes an address and keeps the preview `Host::preview_link` gives, asked for once. Step 12 of the extension API.
- Image and file blocks through an app's host: the insert menu offers Image and File when the editor has a host, which chooses the files (`Host::pick`) and keeps them (`Host::store`, with progress); the reference and facts it gives back are settled into the block with no undo step of their own, and a failed upload offers Retry and Remove. Image blocks are drawn from `Host::image`; a click on a file block calls `Host::open_file`. The host's calls that act at once now take the app context, its futures are polled behind a guard, and its panics are reported as `FaultKind::Host` by `Editor::faults` and `Change::Faulted`. `BlockCx::host` gives a view the host. Step 11 of the extension API.
- `isonomic_editor::model` names `Table`, `Column`, `Align`, `CellKey`, `RowId` and `ColumnId`, and `Content` has a `Table` case: a table's rows, columns and cell texts. A table has no text of its own (`Content::text` is empty, `has_text` false). No standard block type holds a table yet.

## 1.0.0-rc.7, 2026-12-09

Seventh release candidate. Breaking for apps that match on the model's enums: `Content`, `Selection` and `Affinity` are open for later cases, and table row and column IDs hold 128 bits (see Breaking). Markdown copied to the clipboard is readable for an app's types that give a readable form, HTML export writes an app's block as a `div` naming its type, and marks and tunes over a selection skip a block from a newer version. The extension API's steps 6 to 10 and 13, and the guide to it (`docs/extending.md`), are in the `isonomic-editor` crate only behind the `extend-preview` feature, which is not part of the stable surface.

### Breaking

- `isonomic_editor::model::Content`, `Selection` and `Affinity` are now `#[non_exhaustive]`. A `match` on any of them needs a wildcard arm (`_ => ...`); the table block adds a case to `Content` and `Selection` in a later 1.x.
- `RowId` and `ColumnId` hold a `u128` instead of a `u64`, and no longer implement serde's `Serialize` and `Deserialize`. Code that reads or builds their field (`RowId(n)`, `.0`) uses 128-bit numbers. No saved document is affected: these IDs are not saved by any version so far.

### Changed

- HTML export writes a block of an app's type (a name with a dot) as `<div data-block-type="...">` around its text, its children after it, instead of a paragraph. Markdown copied to the clipboard is readable where the type has a form; the typed payload stays lossless.
- Marks and tunes set over a selection that holds a block from a newer version of its type skip that block and change the rest, instead of refusing the whole selection (`Document::is_newer`). Turning such a selection into another type is still refused whole.

### Added

- Behind `extend-preview`: registered tunes (extension API step 9). `editor_model::TuneDef` (name, type, default, rule, title, choices) and `TunePolicy` (`BlockSchema::tunes`: all, none or a named set); `Registry::register_tune`, `tunes`, `tune`, `takes_tune`, `tunes_of`; `ExtensionsBuilder::tune` and `Specs::with_tunes`. The standard background and alignment are the first registered tunes (`editor_blocks::standard_tunes`). A local edit that sets a registered tune on a block whose type does not take it, or to a value that does not fit it, is refused whole (`ModelError::Unfit`); a tune nobody registered is not checked. The block menu shows an app's tune as a switch (`Bool`) or a row per choice, checked when the block has it, and only the tunes a block's type takes.
- Behind `extend-preview`: declared blocks (extension API step 13). `editor_blocks::read_manifest` reads a manifest, a block type as JSON data (type, version, content, children, Enter, properties with their rules, insert menu rows, Markdown choice), into a `DeclaredSpec` to register like any spec. It is given the text and opens nothing; a damaged manifest, one over a limit (64 KiB of text, B27's counts) or one needing a later format or `API_LEVEL` is refused with the fault named (`ManifestError`).
- Behind `extend-preview`: readable forms for an app's types. `BlockSpec::forms` gives `editor_formats::Forms`, used by `Editor::readable_markdown`, `plain_text` and `html`. Form HTML passes an allow-list (`sanitize_html`); a failing form gives way to the default. Saved files stay lossless.
- `docs/extending.md`: the guide to adding block types (specs, views with and without text, commands, keys and typed prefixes, faults, data and versions), its examples compiled as tests with the `extend-preview` feature.
- Behind `extend-preview`: `BlockSpec::duplicate` clears, in the properties of a pasted or duplicated block of the type, what must not exist twice (a vote count, an outside ID); the block it came from keeps them. `Registry::set_duplicate` and `Registry::duplicated` in `editor-model`. A hook that panics leaves the copy as it was. Extension API step 8 is complete.
- Behind `extend-preview`: `host::Host`, what an editor asks the app for when it needs the outside, every method denying by default, given with `ExtensionsBuilder::host`. With a host, a command-click on a web or mail link goes to `Host::open_link` instead of the platform; without one, links open as before. A host that panics counts as a denial. Step 10 of the extension API.
- Behind `extend-preview`: views for an app's types with text (extension API step 6). A view places the element of the block's text, `BlockCx::text`, anywhere in what it draws, and the editor edits it as any text: caret, selection, input methods, marks, undo, paste. Text the view does not place is drawn under its element. `BlockSelection::Text` tells a view where the selection is in its text; `BlockView::hint` is what an empty block says; `BlockView::frame` draws a bar or a fill across the block and its children's rows (`Frame`). A view of a type with text that panics leaves the block drawn as its text alone. `BlockSchema::enter` and `Enter` say what Enter does in the type's text (`Registry::enter`); the standard types keep what they do.
- Behind `extend-preview`: an app's commands (extension API step 7, first part). `BlockCommand` is a pure function from a `CommandCx` (snapshot, selection, target block, new IDs) and plain-data arguments to an `Edit`, a builder over the document's primitive operations and the selection to show. `ExtensionsBuilder::command` adds one, named by the rule for type names; `Command::Custom { name, args }` runs it on the selection, with `CommandArgs` holding the value as canonical JSON. `BlockHandle::run` runs one on the handle's block and `BlockHandle::edit` applies an edit made from the snapshot. Each is one undo step; a command that panics, makes no edit, is not registered or is given arguments past 64 KiB or 64 levels changes nothing. `ExtensionsBuilder::build` now returns `ExtendError` (`Block` or `Command`) instead of `RegisterError`.
- Behind `extend-preview`: `BlockView::menu` gives a block's menu rows (`MenuItem`: title, command, arguments, enabled, checked), shown between the types to turn into and the editor's own rows, at most 32 (`MOST_MENU_ITEMS`). A row runs its command on the block as one undo step, by pointer or by Up, Down and Enter; a row not enabled, or whose command is not registered or says it cannot run, is muted and does nothing. The block menu's rows now carry their titles as `SharedString` (`block_menu_rows`), and `EditorState::open_block_menu_rows` gives the open menu's.
- Behind `extend-preview`: an app's keys and input rules (extension API step 7). `ExtensionsBuilder::key(keystroke, command, args)` binds a keystroke to a command in the whole editor, `key_in(kind, ...)` only while the selection is in a block of that type, which the command gets as its target; a key needs Control, Alt, the platform key or Function, and one the editor binds itself never reaches the app (`KeyError`, `ExtendError::Key`). `BlockSpec::rules` gives typed prefixes (`InputRule`) that turn a paragraph into the type, one undo step, checked when the set is made (`RegisterError::Rule`, which is now `#[non_exhaustive]`).
- Behind `extend-preview`: `BlockHandle::edit_grouped(key, ...)` makes a run of edits with the same key on the same block one undo step, until another local change comes between (merges from other replicas do not break it); `BlockHandle::settle` applies an edit that is no undo step of its own, which undo passes over and which goes with its block when the step that made the block is undone. Extension API step 7 is complete.

### Fixed

- Up and Down in the block menu scroll the row they move to into view when the menu is too short to show all its rows, so Enter never acts on a row that does not show; the tune they move to is ringed differently from what the block has now (#197).

## Earlier

1.0.0-rc.6 is in [`CHANGELOG-rc6.md`](CHANGELOG-rc6.md); 1.0.0-rc.5 is in [`CHANGELOG-rc5.md`](CHANGELOG-rc5.md); 1.0.0-rc.4 is in [`CHANGELOG-rc4.md`](CHANGELOG-rc4.md); 1.0.0-rc.1 to 1.0.0-rc.3 are in [`CHANGELOG-rc1-rc3.md`](CHANGELOG-rc1-rc3.md).
