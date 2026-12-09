# Status

Newest first.

## 2026-12-09: extension API, step 10: the host, and links through it

- `editor_gpui::host` (re-exported as `isonomic_editor::host` behind `extend-preview`): the `Host` trait of B29 with every method defaulting to a denial (`open_link`, `open_file`, `open_mention` give `false`; `image` gives `ImageLoad::Denied`; `store` a ready `Err(HostError::Denied)`; `pick`, `preview_link`, `search_mentions` and `mention` nothing), `HostFuture`, `deny`, `none` and the data types (`Incoming` with `Source`, `Stored`, `Progress`, `Pick`, `LinkPreview`, `MentionHit`, `HostError`). Only `open_link` is called so far.
- A command-click on a link, and the new `EditorView::open_link`, follow a link to a block of this document in the editor as before. Any other link must be a web or mail address (`openable`, as before; a bare domain becomes `https://`). With no host it opens through the platform, exactly as before; with a host it goes to `Host::open_link` with the normalized address, and the platform opens nothing, also when the host declines. A link to a block that is not here goes to the host when its address passes the list.
- Every host call runs behind a catch of the unwind (`Hosted`); a panic counts as a denial and the editor goes on.
- `isonomic-editor`: `ExtensionsBuilder::host(host)`; the view keeps the host across `Editor::load` (`EditorView::set_host`, `host`).
- Not yet: host faults are not listed by `Editor::faults`; `store`, `pick`, `image` (step 11), mentions and link previews (step 12).
- Tests: `editor-gpui/tests/host.rs` (a fake host gets clicks and keeps the list of schemes, a declining and a panicking host, links to blocks, no host opens through the platform, a host with no methods denies everything), `isonomic-editor/tests/host.rs` (through `Extensions`, kept across a load; no host and a set without one open as before), and the doc example in `host`.

## 2026-12-09: text alignment from the block menu

- The component library is pinned at `ef4cf32` (was `60d3866`), which aligns the rows of a paragraph (`ParagraphAlign`, `Paragraph::with_align`) and keeps carets, hit tests and selection on the aligned rows.
- The `align` tune (`editor_blocks::ALIGN_TUNE`, `ALIGNMENTS`: `start`, `center`, `end`, `justify`) sets how a block's text sits in its width. The view reads it for every block whose text has marks (paragraphs, headings, list items, to-dos, quotes, callouts, toggles); code keeps its own layout, and a name it does not know is the start. Start and end follow the text's direction; a justified block stretches the spaces of every row that ends at a soft wrap, and its last row sits at the start.
- The block menu shows the alignments as a strip above the background swatches, under its "Block" heading, with the block's own ringed. Choosing one is one `set_tune` transaction and one undo step; start clears the tune. A code block's menu has no alignment rows.
- The tune rows moved to `editor-gpui/src/block_tunes.rs`, keeping `block_menu.rs` under the size limit.
- Tests: `editor-gpui/tests/align.rs` (the menu, undo and redo; carets and clicks on centered, end and justified text, the last justified row at the start).

## 2026-12-09: blocks from a newer version are not edited

- `Document::apply`, and so `Store::apply` and every command, refuses a local `SetKind`, `SetProp`, `SetTune`, `ReplaceText`, `AddMark` or `RemoveMark` on a block whose `$version` is past its type's registered version (`ModelError::Newer`). Moving, copying and removing it still work, and updates from other replicas are taken in as before. `$version` itself stays under the check of the editor's own keys.
- `ModelError` is `#[non_exhaustive]`, so a variant added later breaks no match outside the crate.
- Test: `editor-blocks/tests/migration.rs`.

## 2026-12-09: extension API, step 5: block views for custom blocks without text

- `editor_gpui::extend` (re-exported by `isonomic_editor::extend` behind `extend-preview`): `BlockView::render` draws a block of an app's type without text (`ContentKind::None`). It gets a read-only `BlockCx` for the call: the block of the frame's snapshot (`id`, `block`, `prop`, read as `BlockRef::prop` reads), `document`, `selection` (`BlockSelection::None` or `Block`), `is_focused`, `is_read_only`, `mode`, `theme`, `depth`, `handle` and `state::<T>` (the view's own per-block state, never saved, dropped when the block leaves the document). The row around what it returns is as wide as it is given and clipped; a press on it selects the block.
- `BlockHandle` edits from a view's event handlers: `set_prop` and `clear_prop` (one transaction through `Store::apply`, one undo step; `false` when the block is gone, the editor is read-only or the store refuses), `select` and `focus_editor`.
- The guard (`editor-gpui/src/guard.rs`): each call is timed by the clock the editor is given (`Clock`; `SystemClock` by default, `ManualClock` in tests) and runs behind a catch of the unwind. Over 1 ms is counted (`FaultKind::Slow`), over 50 ms is a strike (`Stalled`); strikes in three different frames in a row suspend the type (`Suspended`): its blocks are drawn as unknown blocks, data untouched, until `resume`. `Extensions::keep_slow_views` turns suspension for slowness off. A panic draws that block as an unknown block until its revision changes; three panics suspend the type. Each fault is recorded once per type and kind, with a count.
- `isonomic-editor`: `ExtensionsBuilder::block_with_view(spec, view)` (and `block(spec)` as before), `clock`, `keep_slow_views`; `Editor::faults`, `is_suspended`, `resume`; `Change::Faulted`. `EditorView::set_views`, `faults`, `is_suspended`, `resume` and `drawn_by_view` in `editor-gpui`; `EditorEvent::Faulted`.
- `examples/embed` has a block of its own, `demo.rating`: five stars drawn by the demo's view, set by a press through the handle and synced to the other replica.
- Not yet (later steps): the text slot for `Inline` and `Plain` types (a view of a type with text is not used), `width`, `menu`, `frame`, `hint`, `label`, `activate` and keys inside a block's own fields, `edit` with `Edit`, `host`. Edits through a handle are checked writes: a value that does not fit is refused and `set_prop` returns `false`; a handle never writes the editor's `$` keys.
- Tests: `editor-gpui/tests/block_views.rs` (a view that draws and edits, one that panics, one that is slow under a manual clock, `keep_slow_views`), unit tests of the guard, `isonomic-editor/tests/extend.rs` (a panic reported as `Change::Faulted`), `examples/embed/tests/demo.rs` (the rating), and the doc example in `extend`.

## 2026-12-09: extension API, step 2b: block type versions

- `BlockSpec::migrate(from, props)` (default: unchanged) gives an older block's properties as the current version reads them. `Specs::with` hands it to the registry for every app type past version 1 (`Registry::set_migrate`, `editor_model::Migrate`).
- `Document::migrated` runs it for a block whose `$version` (`stored_version`: a whole number of at least 1, else 1) is below the registered version, behind a guard: a migration that panics reads the block as stored. `BlockRef::prop` reads through it. Nothing is written when a document is read.
- `Document::upgrade_ops` gives what the first edit writes: each key whose migrated value differs and fits, then `$version`; keys the migration drops stay. `editor_commands::set_prop` and `set_tune` put them before their own operation. A block newer than the app is not migrated.
- A block made or retyped here is written under its type's version: the command builder records `$version` after a type change and on new blocks from the insert menu, and convert keeps the editor's `$` keys. `set_prop` compares with what the block reads after migration.
- Next: the view caches migrated properties by block and revision (now each read migrates again), and a block newer than the app is not edited (now `set_prop` and `set_tune` still write it).
- Tests: `editor-blocks/tests/migration.rs`.

## 2026-12-09: extension API, step 2a: checked writes

- `Document::apply`, and so `Store::apply`, refuses an `Op::SetProp` that sets a declared property of a registered type to a value that does not fit (`ModelError::Unfit`); the transaction is refused whole and nothing is written. An undeclared key is not checked, so properties of a later app version survive. Of the keys that start with `$`, an edit may only set `$version` (`editor_model::VERSION_KEY`) to the type's registered version, 1 for a type nobody registered.
- Blocks inserted here, as a paste does, are not checked, and neither is what comes from elsewhere: `Document::import` and a store's reading back from its replica keep a value that does not fit, which reads as the default (`BlockRef::prop`).
- `convert_block`, and a paste into an empty paragraph, now set the block's type before its properties, so the properties are checked against the type they belong to.
- Migration on read and the upgrade on the first edit, the other half of step 2, wait on how a spec's `migrate` reaches the model, which holds only schemas.
- Tests: `editor-model/tests/checked_writes.rs`, `editor-store/tests/checked_writes.rs` (two replicas on app versions with different rules).



## 2026-12-09: extension API, step 3: the unknown block

- A block whose type the document's registry does not know is kept whole, as before (ID, type, properties, tunes, text with its marks and atoms, children; normalization leaves it alone and it takes any child), and is now drawn as the *unknown block*: one row that names its type in muted text, with the first line of its text when it has any (`editor-gpui/src/unknown.rs`). Its children are drawn under it as usual and stay editable. Until now it was drawn, and edited, as text.
- It behaves as a block without text: the caret steps over it, a press on its row selects it as a block, a text selection that crosses it takes it whole (copy carries it with its text). It moves, drags, copies, pastes, duplicates and deletes as a block; Delete at the end of the block before it removes it and keeps what is nested in it. It is not typed into, turned into another type (its block menu has no turn-into rows), or matched by find and replace.
- `Registry::edits_text`, `Document::edits_text` and `Document::editable` (the content as the editor works with it: no text for an unknown type) are the one check. The commands read a block's content through it, so every text command (typing, deleting, splitting, marks, links, colors, paste, input rules, the insert menu, select-all, find and replace, `Command::ReplaceText`) refuses inside an unknown block; `convert_block` leaves it as it is. `Registry::content` is unchanged: an unknown type is still stored as rich text, so nothing of its text is reshaped or dropped.
- Normalization now counts an unknown block like a divider at the end of a document: a paragraph follows it, so there is a place to type after it (`editor-commands/tests/normalize.rs` updated).
- Tests: `editor-blocks/tests/unknown_block.rs` (commands refuse, find, convert, copy, duplicate, paste, round trips, normalization), `editor-gpui/tests/unknown_block.rs` (row, press, typing, caret, find, copy and paste), and the end-to-end scenario `an_unknown_block_is_a_block_without_text` (94 in all); `unknown_types_are_kept` now expects the row and the block selection.

## 2026-12-09: extension API, step 4 (second half): extensions in the embed crate

- `isonomic-editor` has an `extend-preview` feature. With it, `extend::Extensions` holds an app's block specs, checked once by `ExtensionsBuilder::build` (`RegisterError` names the first fault), and `Options::extensions` gives them to an editor: `Editor::new`, `from_markdown` and `open` make it with the standard set and the app's types, and `Editor::load` keeps them. `extend` re-exports what a spec is written with (`BlockSpec`, `BlockSchema`, `PropDef`, `PropRule`, `MenuEntry`, `BlockRef` and the rest). Without the feature nothing changes.
- `docs/api.md` describes it as a preview. Tests: `isonomic-editor/tests/extend.rs` (run with the feature, as CI does) and a doc example in `extend`.

## 2026-12-09: extension API, step 4 (first half): an app's block specs

- `editor_blocks::Specs` holds the standard set and an app's specs. `Specs::with` checks the app's: each type has an app's name (`namespace.name`, not in the `isonomic` namespace, not a standard name), matches its spec's name, is registered once with a sound schema, and has menu entries only for itself; the first fault is named (`RegisterError`, now with `Menu`). A built set is cheap to clone and never changes.
- The editor state keeps its `Specs`: its store is made with their registry and its insert menu and the block menu's turn-into rows offer their types. `EditorState::new_with`, `from_markdown_with`, `open_with`, `load_with`, `preview_with` and `over_with` take a set; the constructors without `_with` use the standard set, as before.
- Not yet: `Extensions` and `Options::extensions` in `isonomic-editor`, behind the `extend-preview` feature, which is the other half of step 4.
- Tests: `editor-blocks/tests/specs.rs`, `editor-gpui/tests/app_types.rs` (an app type offered and inserted from the insert menu, and among the turn-into types).

## 2026-12-09: extension API, step 1: names, property rules, checked registration

- `editor_model::names` holds the naming rule of B23: a segment is `[a-z][a-z0-9_]*` of at most 32 bytes, an app's name two to four segments of at most 64 bytes outside the `isonomic` namespace, a standard name one segment, and keys starting with `$` are the editor's.
- `PropDef` gains an optional `PropRule` (`Range`, `MaxBytes`, `OneOf`, `Items`) and `fits`. `Registry::register` checks a type before it goes in (its name, not twice, version at least 1, at most 64 properties, each named by one segment, once, with a default that fits) and returns `RegisterError`; `editor_blocks::try_registry_of` names a fault in a set, and `registry_of` leaves a refused spec out. `editor_commands::set_prop` now also checks the rule.
- `Document::block_ref` and `BlockRef::prop` read a declared property as stored when it fits and as its default otherwise; undeclared properties and types nobody registered read as stored. Nothing is checked on write yet (step 2).
- Tests: `editor-model/tests/registration.rs`, `editor-blocks/tests/registry.rs`.

Earlier entries: [`status-2026-12-09-after-rc5.md`](status-2026-12-09-after-rc5.md), [`status-2026-12-09-rc5.md`](status-2026-12-09-rc5.md), [`status-2026-12-09-rc4.md`](status-2026-12-09-rc4.md), [`status-2026-12-09-rc3.md`](status-2026-12-09-rc3.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-04.md`](status-2026-12-04.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).
