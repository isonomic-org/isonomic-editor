# Status

Newest first.

## 2026-12-09: extension API, step 12: mentions and bookmarks through the host

- Typing `@` at the start or after a space, outside code, in an editor with a host opens the mention menu (`MentionMenu`, `EditorState::mention_menu`, `mention_shown`). Each change of the query emits `EditorEvent::MentionQuery`, and the view asks `Host::search_mentions` once per kind: `user`, `page`, `date` (`STANDARD_MENTION_KINDS`), then the app's (`ExtensionsBuilder::mention_kind(name, title)`, named as block types are, carried by `Hosted::with_mention_kinds`). A newer query drops the searches before it with their futures, and an answer to a replaced search is refused (`set_mention_hits` gives `false`). Hits are grouped by kind, at most 50 (`MOST_HITS`), labels cut to 256 bytes. Up, Down, Enter and Escape work the menu.
- Choosing a hit replaces the `@` and query with an inline atom `mention` holding `kind`, `id` and `label`, then a space, as one undo step (`editor_commands::insert_mention`, `mention_atom`, `mention_of`, `cut_to`). Atoms are drawn as their label (`@Ada`), standing for their one placeholder character, so carets and selections are unchanged. Markdown and HTML already wrote the label; with no host the label is still drawn. A click on a mention calls `Host::open_mention`; when the host opens nothing the click places the caret (`EditorView::mention_at`).
- The `bookmark` block (`kinds::BOOKMARK`, properties in `editor_blocks::bookmark`: `url`, `title`, `description`, `site`, `image`), offered with a host. An empty one shows a field for its address; Enter sets it, when it is a web or mail address, as one undo step. With an address and no title, the view asks `Host::preview_link` once and settles the preview, held to its limits, with no undo step. The row shows the title, description and site, and a press opens the address as a link does. With no host it shows what it holds and asks nothing.
- `Hosted::search_mentions`, `mention` and `preview_link` are guarded like the other calls.
- Not yet: live labels from `Host::mention` (a renamed person shows the saved label), dates as their own atoms.
- Tests: `editor-gpui/tests/mentions.rs` (a fake host: replaced searches dropped, a late answer refused, the choice saved as one step; limits and no menu without a host or inside an address; a click opens a mention; labels kept without a host; a bookmark asks once, keeps a cut preview, and another editor asks nothing; a bookmark removed before its preview drops it), `isonomic-editor/tests/host.rs` (mention kind names).

## 2026-12-09: extension API, step 11: images and files through the host

- Standard `image` and `file` blocks (`kinds::IMAGE`, `kinds::FILE`): no text, no children, properties in `editor_blocks::media` (`reference`, at most 2,048 bytes; `name`, `mime`, `bytes`; an image's `width` and `height`). The insert menu offers Image and File only to an editor with a host.
- Choosing one makes the empty block as one undo step (`EditorEvent::Choose`), then the view calls `Host::pick`. The first file chosen goes into the block, the others into new blocks after it (one more step). Each goes to `Host::store`; its `Progress` wakes the view to draw it. The `Stored` reference and facts are settled into the block with `EditorState::settle_edit`, no undo step of their own. On failure, or a reference that is empty or too long, the row offers Retry and Remove. At most 16 uploads run per editor (`MOST_UPLOADS`); the others wait. An upload into a block that leaves the document is dropped with its future, and a late result is dropped. `EditorView::upload`, `retry_upload`, `choose_for`, `upload_status` (`UploadStatus`).
- An image block with a reference is drawn from `Host::image`, asked once per reference; a pending answer is awaited. A file block shows its name and size; a click calls `Host::open_file`. With no host, both show a placeholder.
- The host's calls that act at once take the app context (`store`, `pick`, `open_file`, `open_link`, `open_mention`). `Hosted` polls the host's futures behind a guard as well. A panic counts as a denial and is recorded as `FaultKind::Host` (empty type name), listed by `Editor::faults` and sent once as `Change::Faulted`. `BlockCx::host` gives a view the editor's host. `EditorView::set_host` takes the context.
- Guards: a host's future is caught when polled and when dropped (a block removed mid-upload, a view let go). A pending choice is kept by the view, one per block, and dropped with the block; a second one for the same block is ignored. Uploads into a block that is gone or no longer an image or file are dropped, and as many waiting uploads start as there is room for. Setting another host forgets the images the first one gave.
- Built on `EditorState::settle_edit` from the grouped and settled edits.
- Not yet: paste and drop of images and files, a preview while an image uploads, the export's reference function.
- Tests: `editor-gpui/tests/uploads.rs` (a fake host: success with progress and one undo step; failure, retry, a reference past its limit; a block removed in mid-upload drops the future and a late answer; many files and the limit of running uploads; a host and a future that panic; no host offers nothing), `isonomic-editor/tests/host.rs` (`BlockCx::host`, host faults through `Editor::faults` and `Change::Faulted`).

## 2026-12-09: the model's enums open for later cases

- `editor_model::Content`, `Selection` and `Affinity`, which `isonomic-editor` re-exports in `model`, are `#[non_exhaustive]`, as `docs/api.md` promises for the stable enums; the table block (M3) adds a case to each. Every match on them outside `editor-model` has a wildcard arm now: an unknown content reads as no text, an unknown selection as selecting nothing (and is put back on the document's first text, as any selection that points nowhere is).
- `RowId` and `ColumnId` hold 128 bits instead of 64, and derive no serde traits: nothing writes them, and the table block will write them as hex text, as block IDs are.
- This must land before 1.0.0, after which these would be breaking changes; the table block builds on it.

## 2026-12-09: extension API, step 8, second part: duplicate

- `BlockSpec::duplicate(&self, props: &mut Props)` (default: nothing) is called on the properties of each copy a paste or a duplicate makes of a block of the type, to clear what must not exist twice. `editor_blocks::Specs` hands it to the registry (`Registry::set_duplicate`, `Duplicate`, `DuplicateFn`), and the commands' placing of copies (`editor-commands`, shared by `insert_fragment` and `duplicate_blocks`) reads it through `Registry::duplicated`. The original keeps its properties; a hook that panics leaves the copy's as they were. The hook gets the properties as stored (maybe of an earlier version); the editor's own `$` keys stay the original's whatever it does, and a copy it takes past a limit goes in as it was, so a paste never fails for a hook. A cut and paste is a paste and calls it; moving a block does not (B25 says so).
- Tests: `editor-blocks/tests/duplicate.rs` (duplicate, paste of blocks, a panicking hook, the editor's own keys and a copy past a limit, a nested copy and the typed payload from another app).

## 2026-12-09: extension API, step 7, last part: grouped and settled edits

- `BlockHandle::edit_grouped(cx, key, make)` and `EditorState::apply_grouped`: an edit that follows one with the same key on the same block, with no other local change between (the state counts local changes; merges from other replicas are not counted), joins its undo step through the store's `join_next`. A slider dragged or a field written through on each keystroke is one undo step.
- `BlockHandle::settle(cx, make)` and `EditorState::settle_edit`: applied with `Store::apply_unrecorded`, so it is no undo step; undo passes over it, and undoing the step that made the block removes the block with what was settled into it. The selection stays, and it does not break a run of grouped edits. Both take a `CommandCx` with the block as target and run behind a guard.
- Only an edit that wrote something starts or goes on with a run, so a first event at the value already there joins nothing. A settled edit reaches only its block and what is under it; one that touches any other block is refused whole. Like any change, it clears redo (B26 says so).
- Step 7 of the build plan is done.
- Tests: `editor-gpui/tests/handle_edits.rs` (a run undone at once, kept across a settled edit, broken by another key and by another change; a first edit that changes nothing; a settled value that undo passes over and that goes with its block; a settled edit outside its block, and one that panics, refused).

## 2026-12-09: selection-wide marks and tunes skip a block from a newer version

- `editor_commands::set_tune` and the mark commands (`toggle_mark`, `toggle_highlight`, `set_link`, `set_color`, and `selection_has` and `selection_value`, which the toolbar reads) leave a block from a newer version out and change the rest of the selection, instead of making a transaction that `Store::apply` refuses whole. `Document::is_newer` (new, in `editor-model`) tells such a block; the check in `Document::apply` uses it. `docs/spec/extension-host.md` (B28) says so.
- Tests: `editor-blocks/tests/migration.rs`: `ReplaceText`, `AddMark` and `RemoveMark` on a newer block are refused; a mark, color, highlight or tune over it and a paragraph changes only the paragraph.

## 2026-12-09: the block menu scrolls to the row the keys move to

- Up and Down in the block menu scroll the moved-to row into view when the menu is held shorter than its rows (`EditorView` keeps the menu's scroll; it starts at the top each time the menu opens). The space above the first row and below the last is a row of its own rather than padding, so a row scrolled to an edge is not drawn under it. `block_menu_bounds` stays where the menu is, however far it has scrolled.
- The tune a key moved to (an alignment or a background) is ringed in the ring color; what the block has now is ringed in the muted color, so the two no longer look the same.
- Test: `editor-gpui/tests/block_menu.rs` (`keys_scroll_the_moved_to_row_into_view`). Closes #197.
- The row handle (`handle`, `row_with_handle`, `GUTTER_REMS`) moved from `block_menu.rs` to `block_handle.rs`, which keeps `block_menu.rs` under the size limit.

## 2026-12-09: extension API, step 10: the host, and links through it

- `editor_gpui::host` (re-exported as `isonomic_editor::host` behind `extend-preview`): the `Host` trait of B29 with every method defaulting to a denial (`open_link`, `open_file`, `open_mention` give `false`; `image` gives `ImageLoad::Denied`; `store` a ready `Err(HostError::Denied)`; `pick`, `preview_link`, `search_mentions` and `mention` nothing), `HostFuture`, `deny`, `none` and the data types (`Incoming` with `Source`, `Stored`, `Progress`, `Pick`, `LinkPreview`, `MentionHit`, `HostError`). Only `open_link` is called so far.
- A command-click on a link, and the new `EditorView::open_link`, follow a link to a block of this document in the editor as before. Any other link must be a web or mail address (`openable`, as before; a bare domain becomes `https://`). With no host it opens through the platform, exactly as before; with a host it goes to `Host::open_link` with the normalized address, and the platform opens nothing, also when the host declines. A link to a block that is not here goes to the host when its address passes the list.
- Every host call runs behind a catch of the unwind (`Hosted`); a panic counts as a denial and the editor goes on.
- `isonomic-editor`: `ExtensionsBuilder::host(host)`; the view keeps the host across `Editor::load` (`EditorView::set_host`, `host`).
- Not yet: host faults are not listed by `Editor::faults`; `store`, `pick`, `image` (step 11), mentions and link previews (step 12).
- Tests: `editor-gpui/tests/host.rs` (a fake host gets clicks and keeps the list of schemes, a declining and a panicking host, links to blocks, no host opens through the platform, a host with no methods denies everything), `isonomic-editor/tests/host.rs` (through `Extensions`, kept across a load; no host and a set without one open as before), and the doc example in `host`.

## 2026-12-09: a turn into with properties that do not fit changes nothing

- `editor_commands::convert_block` gives `None` when the properties it is given do not fit what the target type declares (a value out of a rule's range, or of another type); no block of the selection changes, also those of the target's type already. Pinned by a test; `docs/spec/extension.md` (B24, Turn into) now says so, which it did not before; the code was not changed.
- Test: `editor-blocks/tests/registry.rs` (`a_turn_into_whose_properties_do_not_fit_the_target_changes_nothing`).

## 2026-12-09: a block handle outlives its editor safely

- Test only: a `BlockHandle` used after its editor is dropped returns `false` from `set_prop`, `clear_prop` and `select` and does not panic (`editor-gpui/tests/block_views.rs`, `a_handle_whose_editor_is_gone_changes_nothing`).

## 2026-12-09: extension API, step 7, third part: keys and input rules

- `editor-commands`: `InputRule { prefix, kind, props }` (`InputRule::new`, `prop`, `prefix_fits`), `input_rule_with`, which tries an app's rules after the standard ones. An app's rule fires in a paragraph whose text up to the caret is its prefix: the prefix goes and the block takes the rule's type and properties, as one `InputRule` transaction and undo step. A type without text takes it only when the prefix is all the paragraph holds, with a paragraph after it for the caret. `MOST_RULES` (16 per type), `MOST_PREFIX_BYTES` (16).
- `editor-blocks`: `BlockSpec::rules`; `Specs::with` refuses a rule that names another type, an empty or overlong prefix, a standard rule's prefix, one another rule has, or more than 16 for a type (`RegisterError::Rule`); `Specs::rules`. The editor's typing reads them.
- `editor-gpui`: `AppKeys` (`AppKeys::new` from `KeySpec`s: keystroke, type or none, command, arguments; `KeyError`: not a keystroke, no Control, Alt, platform or Function modifier, the same key twice in one scope, more than `MOST_KEYS`), `EditorView::set_keys`. A key-down listener on the editor sees only keys no binding of the editor took, so a standard binding cannot be taken over. A key of the type of the block the selection is in comes first, with that block as the command's target; a key for the whole editor runs on the selection. A read-only editor runs none.
- A rule's prefix and any standard rule's or other rule's may not start one another (`InputRule::overlaps`), since the first to fire would hide the other. A key that typing may reach is refused: one without Control, the platform key or Function, and one with Alt but neither of those, since on many layouts Option and Control with Alt type characters; a key-down that typed a character of its own is left to typing. A key the editor binds itself is accepted and never reaches the app (the specification says so now, B23).
- `isonomic-editor`, behind `extend-preview`: `ExtensionsBuilder::key` and `key_in`, `ExtendError::Key`, the keys kept with the view across `Editor::load`, re-exports.
- Tests: `editor-gpui/tests/app_keys.rs` (a prefix to an app type with text and one without, its undo step, keys by scope, the editor's binding first, read-only, refused keys) and `editor-blocks/tests/specs.rs` (refused rules).

## 2026-12-09: extension API, step 7, second part: block menu rows from a view

- `BlockView::menu` (asked once each time the menu opens, behind the guard) returns `MenuItem`s: `title`, `command`, `args`, `enabled`, `checked`, made with `MenuItem::new` and its builders. The block menu shows them after the turn-into rows and before the tunes and the editor's own rows, at most `MOST_MENU_ITEMS` (32). A checked row shows a check mark; a row that is not enabled, whose command is not registered, or whose command's `is_enabled` says no (or panics), is muted and does nothing.
- Choosing a row (`BlockAction::Custom(index)`) runs `EditorState::run_command` with the block as the target: one transaction, one undo step. Up, Down and Enter reach the rows as any other.
- A `menu` that panics adds no rows and is recorded as a fault of the block, like a panicking `render`.
- `block_menu_rows` and the new `EditorState::open_block_menu_rows` give titles as `SharedString`, since a view's rows are not static text.
- Tests: `editor-gpui/tests/view_menu.rs` (the rows' place and command, undo, a row not enabled and one with no command, keys and Enter, the limit, a panicking menu).

## 2026-12-09: extension API, step 7, first part: commands

- `editor-commands`: `BlockCommand` (`name`, `run`, `is_enabled`), `CommandCx` (document, selection, target, registry, `new_id`), `Edit` (insert, remove and move a block, set its type, set or clear a property or tune, replace text, add or remove a mark, the selection after it; `into_transaction`), `Commands` (checked when made: names by the rule for an app's names, once, at most 1,024; `CommandError`), `args_fit` and the limits of B27 on arguments (64 KiB as `PropValue::size` counts, 64 levels). `Commands::run` catches a panic and gives `None`, as it does for an empty edit.
- `editor-formats`: `value_to_json` and `value_from_json`, one property value as canonical JSON text, at most 64 levels.
- `editor-gpui`: `EditorState::set_commands`, `commands`, `run_command(name, args, target)` and `apply_edit`; `BlockHandle::run` (the command with the handle's block as its target) and `BlockHandle::edit` (an `Edit` made from the snapshot of that moment). Each applied edit is one undo step; a read-only editor applies none.
- `isonomic-editor`, behind `extend-preview`: `ExtensionsBuilder::command`, `Command::Custom { name, args }`, `CommandArgs` (`new`, `value`, `as_json`; arguments past the limits are held as none and run nothing), `ExtendError`, re-exports of the command types. The commands stay with an editor across `Editor::load`.
- App code runs behind a guard: a command's `run` and `is_enabled`, and the closure of `BlockHandle::edit`, which gets a `CommandCx` (with the block as its target and new IDs for blocks it inserts). A command whose `is_enabled` says no does not run. Arguments holding NaN or an infinity are held as none, since JSON has neither. `Edit::into_transaction` is hidden from the documentation: the model's transactions stay outside the stable surface.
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

Earlier entries: [`status-2026-12-09-rc6.md`](status-2026-12-09-rc6.md), [`status-2026-12-09-rc5.md`](status-2026-12-09-rc5.md), [`status-2026-12-09-rc4.md`](status-2026-12-09-rc4.md), [`status-2026-12-09-rc3.md`](status-2026-12-09-rc3.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-04.md`](status-2026-12-04.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).
