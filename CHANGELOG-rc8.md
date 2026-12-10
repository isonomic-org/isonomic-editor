# Changelog: 1.0.0-rc.8

Later versions are in [`CHANGELOG.md`](CHANGELOG.md).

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
