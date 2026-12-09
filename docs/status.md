# Status

Newest first.

## 2026-12-09: extension API, step 7, first part: commands

- `editor-commands`: `BlockCommand` (`name`, `run`, `is_enabled`), `CommandCx` (document, selection, target, registry, `new_id`), `Edit` (insert, remove and move a block, set its type, set or clear a property or tune, replace text, add or remove a mark, the selection after it; `into_transaction`), `Commands` (checked when made: names by the rule for an app's names, once, at most 1,024; `CommandError`), `args_fit` and the limits of B27 on arguments (64 KiB as `PropValue::size` counts, 64 levels). `Commands::run` catches a panic and gives `None`, as it does for an empty edit.
- `editor-formats`: `value_to_json` and `value_from_json`, one property value as canonical JSON text, at most 64 levels.
- `editor-gpui`: `EditorState::set_commands`, `commands`, `run_command(name, args, target)` and `apply_edit`; `BlockHandle::run` (the command with the handle's block as its target) and `BlockHandle::edit` (an `Edit` made from the snapshot of that moment). Each applied edit is one undo step; a read-only editor applies none.
- `isonomic-editor`, behind `extend-preview`: `ExtensionsBuilder::command`, `Command::Custom { name, args }`, `CommandArgs` (`new`, `value`, `as_json`; arguments past the limits are held as none and run nothing), `ExtendError`, re-exports of the command types. The commands stay with an editor across `Editor::load`.
- Not yet (the rest of step 7): block menu rows from `BlockView::menu`, keys, input rules, `edit_grouped` and `settle`.
- Tests: `isonomic-editor/tests/commands.rs` (a command by name and its undo step, a panicking one, arguments past each limit, a read-only editor, arguments compared as canonical text, refused names), `editor-gpui/tests/block_views.rs` (a handle's edit and command on its block, one undo step each).

## 2026-12-09: extension API, step 6: the text slot

- `editor_gpui::extend` (and `isonomic_editor::extend`, behind `extend-preview`): an app's view now draws blocks of its types with text too. `BlockCx::text` gives the element of the block's own text once; the view places it anywhere in what it returns, and text it does not place is drawn under what it returns. The editor keeps the caret, selection, input methods, marks, the format toolbar, undo and paste in it, with no code in the view. A press inside such a row places the caret, as in any text; only rows of types without text select the block on a press.
- `BlockSelection::Text(range)`: the whole selection is in the block's text (a caret is an empty range).
- `BlockView::hint`: what an empty block of the type says while the caret is in it, drawn muted and not part of the document. `BlockView::frame`: `Frame::Bar` or `Frame::Fill` with a background color name of the block menu (`editor_blocks::BACKGROUNDS`), drawn on the block's row and every row under it from where the block's text starts; another name draws nothing. Both are called behind the guard, like `render`.
- A view of a type with text that panics, or whose type is suspended, leaves the block drawn as its text alone, still editable, rather than as an unknown block. A type without text whose view panicked or is suspended stays drawn as an unknown block in every frame until it changes or is resumed; before, it was drawn so only in the frame of the fault and as an empty text row after it.
- A block's frame is asked of its view once per drawing of its rows, however many rows under it are in view (`EditorView::frame_marks` tells how many frames a row drew).
- `editor-model`: `Enter` (`SameKind`, `Paragraph`, `LineBreak`, `#[non_exhaustive]`), `BlockSchema::enter` (the field and a builder), `Enter::default_for`, `Registry::enter`. `split_block` reads it: the standard list items continue with the same type as before, code and any plain text take a line break, any other type is followed by a paragraph.
- The row's node and hint: the projection keeps hints as shared strings, so an app's hint is cached with the node like a standard one.
- Tests: `editor-gpui/tests/text_views.rs` (typing, marks with undo, an input method, paste and its undo in a custom text block; selection seen by the view; text not placed; Enter by type; the view's hint; frames asked for children; a panicking view's text stays editable) and `editor-model/tests/registration.rs` (Enter defaults).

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

## 2026-12-09: a Compact editor grows with its text

- With the Compact preset the rows list sizes itself to its rows (the list's inferred sizing) and the editor and its wrapper take that height instead of filling their parent, so a message box grows as lines are added and shrinks as they go (`EditorState::grows`). The Document preset fills its parent and scrolls, as before; ReadOnly keeps what the editor did, so a compact editor made read-only keeps growing (`EditorState::grows`, `set_grows`; `isonomic-editor` sets it from `Mode::Compact`, read-only or not).
- `EditorView::rows_bounds` gives where the rows were laid out in the last frame. Tests in `editor-gpui/tests/compact_grows.rs`.

## 2026-12-09: extension API designed

- The design of custom block types and the host interface is in the specification: `docs/spec/extension.md` (B23 to B26: block types and registration, block views, formats and paste, commands) and `docs/spec/extension-host.md` (B27 to B31: limits and faults, versions, the host, which crate holds what, and the order to build it in, fourteen small steps). B6 and B13 point to it. No code changed.
- What it settles: app types are named `namespace.name` and registered once, before a document opens, in one `Extensions` value given through `Options`; a type nobody registered is kept whole and drawn as an unknown block; a view draws its block and edits only by handing back an `Edit`; no format needs app code; a block's schema version travels as the reserved property `$version`; a panic or a slow view costs the view, never the data.

## 2026-12-09: block backgrounds from the block menu

- The block menu has a row of background swatches, between its types and its block actions: "None" and six theme colors. Pressing one, or reaching it with Up and Down and pressing Enter, sets the block's `background` tune (`editor_blocks::BACKGROUND_TUNE`, names in `BACKGROUNDS`) through the new `editor_commands::set_tune`, one undo step; the row is drawn on the light theme color of that name. A name the view does not know draws no background.
- The block menu is held to the space below where it opens (at least twelve rems) and its rows scroll past that, so its last rows never fall outside the window; the end-to-end scenario `copy_link_and_follow_it` checks that it fits and reaches Copy link with Up and Enter.
- Text alignment, the other tune the specification names first, needs the component library's text element to align lines; it is asked for there.
- Tests: `editor-blocks/tests/tunes.rs` (the command on block selections and a caret, JSON round trip) and two view tests in `editor-gpui/tests/block_menu.rs` (menu, undo and redo, keys and Enter).

## 2026-12-09: scrolling while blocks are dragged

- Blocks dragged by their handle and held past the top or the bottom scroll the rows each frame, as a drag selection does, and where they would go follows the row now at the edge; letting go there moves them (`drag.rs`, `motion.rs`).
- New end-to-end scenario `a_block_dragged_past_the_bottom_scrolls` (93 in all): the first of 80 paragraphs, held past the bottom, lands past the 30th.

## 2026-12-09: end-to-end suite through the shared UI QA workflow

- `.github/workflows/editor-e2e.yml` calls the organization's shared UI QA workflow at a fixed commit, on Linux and Windows, every night and by hand, instead of a matrix of its own; macOS stays off. Each system's `runs/editor/` folder is uploaded as `ui-qa-linux` and `ui-qa-windows` (#98).

## 2026-12-09: end-to-end suite nightly on Linux and Windows

- `.github/workflows/editor-e2e.yml` runs the end-to-end suite every night on Linux and Windows, and by hand; macOS runs only when started by hand with the `macos` input (default off), never on the nightly run (#98).

## 2026-12-09: Markdown code spans bind before marks

- The inline Markdown reader finds the code spans of a stretch once, the way it reads them (a run of backticks not escaped, to the next run of as many), and a search for the closer of bold, italic, strikethrough, underline or highlight skips over them (#185). So ``*a `*` b*`` reads as italic around code holding `*`. Link text and addresses are found as before.
- The count of asterisks that decides how a run of three closes bold and italic together skips code spans too.
- The writer writes a link address that holds a backtick in angle brackets with the backtick escaped, so the backtick starts no code span. A raw backtick in an address written by hand can still pair with a later one and hide a mark's closer; the text is kept.
- New tests in `editor-blocks/tests/markdown_code_in_marks.rs`, among them a seeded round trip over bold, italic, strikethrough and code laid over text made of asterisks, underscores, backticks, `=` and `~`.

## 2026-12-09: deeply nested blocks carried in Markdown

- The Markdown reader reads the canonical JSON in a tagged fence with the canonical reader's parser, under the document's limits on block depth and value nesting (#183). Before, the fence was parsed with a fixed nesting limit, so 31 levels of blocks without a Markdown form, each holding a value 64 levels deep, came back as one code block holding their JSON.
- New test in `editor-formats/tests/nesting.rs`: 31 levels of such blocks write to Markdown and read back with their IDs, depths, properties and text, on a 2 MiB stack.

## 2026-12-09: Markdown list items indented with tabs

- The Markdown reader counts a tab before a list marker to the next multiple of four columns (#184): `- a`, then a tab and `- b`, reads as `b` nested under `a`, as with four spaces; before, the line read as a paragraph. The specification (B12) says so.
- New tests in `editor-blocks/tests/markdown_tabs.rs`; the case of a tab before `- b` in `markdown_markers.rs`, which expected a paragraph, is gone.

Earlier entries: [`status-2026-12-09-rc5.md`](status-2026-12-09-rc5.md), [`status-2026-12-09-rc4.md`](status-2026-12-09-rc4.md), [`status-2026-12-09-rc3.md`](status-2026-12-09-rc3.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-04.md`](status-2026-12-04.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).
