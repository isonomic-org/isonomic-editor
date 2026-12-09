# Status

Newest first.

## 2026-12-09: extension API, step 11: images and files through the host

- Standard `image` and `file` blocks (`kinds::IMAGE`, `kinds::FILE`): no text, no children, properties in `editor_blocks::media` (`reference`, at most 2,048 bytes; `name`, `mime`, `bytes`; an image's `width` and `height`). The insert menu offers Image and File only to an editor with a host.
- Choosing one makes the empty block as one undo step (`EditorEvent::Choose`), then the view calls `Host::pick`. The first file chosen goes into the block, the others into new blocks after it (one more step). Each goes to `Host::store`; its `Progress` wakes the view to draw it. The `Stored` reference and facts are settled into the block with `EditorState::settle_edit`, no undo step of their own. On failure, or a reference that is empty or too long, the row offers Retry and Remove. At most 16 uploads run per editor (`MOST_UPLOADS`); the others wait. An upload into a block that leaves the document is dropped with its future, and a late result is dropped. `EditorView::upload`, `retry_upload`, `choose_for`, `upload_status` (`UploadStatus`).
- An image block with a reference is drawn from `Host::image`, asked once per reference; a pending answer is awaited. A file block shows its name and size; a click calls `Host::open_file`. With no host, both show a placeholder.
- The host's calls that act at once take the app context (`store`, `pick`, `open_file`, `open_link`, `open_mention`). `Hosted` polls the host's futures behind a guard as well. A panic counts as a denial and is recorded as `FaultKind::Host` (empty type name), listed by `Editor::faults` and sent once as `Change::Faulted`. `BlockCx::host` gives a view the editor's host. `EditorView::set_host` takes the context.
- Guards: a host's future is caught when polled and when dropped (a block removed mid-upload, a view let go). A pending choice is kept by the view, one per block, and dropped with the block; a second one for the same block is ignored. Uploads into a block that is gone or no longer an image or file are dropped, and as many waiting uploads start as there is room for. Setting another host forgets the images the first one gave.
- Built on `EditorState::settle_edit` from the grouped and settled edits.
- Not yet: paste and drop of images and files, a preview while an image uploads, the export's reference function.
- Tests: `editor-gpui/tests/uploads.rs` (a fake host: success with progress and one undo step; failure, retry, a reference past its limit; a block removed in mid-upload drops the future and a late answer; many files and the limit of running uploads; a host and a future that panic; no host offers nothing), `isonomic-editor/tests/host.rs` (`BlockCx::host`, host faults through `Editor::faults` and `Change::Faulted`).

## 2026-12-09: release candidate 1.0.0-rc.7

- The `isonomic-editor` crate is at 1.0.0-rc.7, tagged `v1.0.0-rc.7`. The CHANGELOG section names what changed since 1.0.0-rc.6, with a Breaking part for apps that match on `model::Content`, `Selection` or `Affinity`, or use `RowId` and `ColumnId`; `docs/integration.md` pins the new tag.

## 2026-12-09: extension API, step 9: registered tunes

- `editor-model` (`tunes.rs`): `TuneDef { def: PropDef, title, choices }` (`TuneDef::new`, `choice`, `fits`: the type and rule, and one of the choices when there are any), `TuneChoice`, `TunePolicy` (`All`, the default, `None`, `Only(names)`; `BlockSchema::tunes`), `MOST_TUNES` (1,024). `Registry::register_tune` checks the name (standard or an app's), that it is new, and that its default and every choice fit (`RegisterError::Tune`). `Registry::tunes`, `tune`, `takes_tune` (a type nobody registered takes every tune), `tunes_of`.
- Checked tune writes: a local `SetTune` of a registered tune on a block whose type does not take it, or to a value that does not fit, is refused whole with `ModelError::Unfit`; clearing one is always allowed, and a tune nobody registered is kept and not checked, as an undeclared property is. Values from elsewhere are not refused.
- `editor-blocks`: `standard_tunes` (`align` and `background`, with their choices and titles, `ALIGN_TITLES`, `BACKGROUND_TITLES`), registered with every registry the crate makes; `Specs::with_tunes` adds an app's tunes, each named by the rule for an app's names.
- The block menu shows the standard tunes only when the block's type takes them, then an app's tunes the type takes: a switch row for a `Bool` tune and a row per choice for another (`BlockAction::Tune`), checked when the block has it. A switch turns over; a choice is set, or cleared when the block has it already; one `set_tune` transaction and undo step. Only the app's own views draw an app's tune.
- A tune the menu could not set (neither a `Bool` nor with choices) is refused when registered. A switch writes the opposite of what the block has, the default written as no value; a choice the block has goes back to the default. App tune rows have the "Block" heading also when no standard strip is shown. `MOST_TUNES` counts an app's tunes, not the standard ones. The block menu's drawing moved to `block_menu_view.rs`.
- `isonomic-editor`, behind `extend-preview`: `ExtensionsBuilder::tune`, re-exports of `TuneDef`, `TuneChoice`, `TunePolicy`, `MOST_TUNES`.
- Tests: `editor-blocks/tests/registered_tunes.rs` (the standard tunes; refused tunes; writes checked by definition and by type; clearing; an unregistered tune kept; a tune set, synced to a second store and undone, the undo synced too; a pasted value that does not fit kept; a switch on by default; a mixed selection refused whole), `editor-gpui/tests/app_tunes.rs` (rows, switches, choices, a type that takes only some tunes).

## 2026-12-09: extension API, step 13: the manifest reader

- `editor_blocks::read_manifest(text)`: a declared block (B30) from its manifest, a JSON object of format `MANIFEST_FORMAT` (1) at an `API_LEVEL` (1): `type`, `version`, `content` (`inline`, `plain`, `none`), `children` (`any`, `none` or a list of types), `enter`, `props` (name, type, default, and a rule: `range`, `max_bytes`, `one_of`, `items`), `menu` (title, keywords, properties) and `markdown` (`fence`, the lossless default, or `text`, the block's text in readable Markdown). The result, `DeclaredSpec`, is a `BlockSpec` checked as registration checks it, so one that reads registers.
- It is given the text and opens nothing. Refused, with the fault named (`ManifestError`): text over 64 KiB (`MOST_MANIFEST_BYTES`) or nested past 16 levels, not one JSON object, a field missing or wrong or unknown, a format or level above this reader's, a type that is not an app's name or that registration refuses, and B27's counts (children types, menu rows, titles, properties). The strings a spec hands out for the life of the program are kept only for a manifest that reads whole.
- Unknown fields are refused at every level (properties, rules, menu rows too); a menu row's properties must be declared and fit; names in a list of children must be type names, each once; `text` Markdown needs a type with text; format and level `0` are refused, and a later format (`ManifestError::Format`) is told from a later API level (`Level`). The strings a spec keeps for the life of the program are kept once each, so reading a manifest again keeps nothing new. The format is written in `docs/spec/manifest.md`.
- Not yet: `tunes` in a manifest (it comes with the tune registry).
- `isonomic-editor`, behind `extend-preview`: `read_manifest`, `DeclaredSpec`, `ManifestError`, `API_LEVEL`, `MOST_MANIFEST_BYTES`.
- Tests: `editor-blocks/tests/manifests.rs` over 34 fixtures in `corpus/fixtures/manifests` (good manifests, damaged ones, one over each limit, ones at a higher level), and odd short texts.

## 2026-12-09: extension API, step 8, first part: readable forms

- `editor-formats`: `Forms` (`markdown`, `html`, `plain`, each given a `BlockRef`, for one block without its children), `FormSet` (by type, cheap to clone), `MarkdownMode` (`Lossless`, the default, and `Readable`), `to_markdown_with`, `to_html_with`, `to_plain_text_with`, `MOST_FORM_BYTES` (1 MiB). A form is called behind a catch of the unwind; a panic, nothing, or more than the limit gives the default form. Readable Markdown writes the form's lines indented to the block's depth, a blank line after, then the block's children; it is not read back as the block. Lossless Markdown is what it was.
- `sanitize_html`: the allow-list for markup from elsewhere. It keeps a fixed set of tags (paragraphs, headings, lists, quotes, code, tables, inline marks) with no attributes, and `a` with an `href` of an allowed scheme (`https`, `http`, `mailto`), escaped. It leaves out every other tag and attribute, comments and declarations, and what scripts, styles, frames and templates hold. Text is escaped, entities kept. Its output is balanced: it closes only tags it opened, closes what is still open at the end, and opens no link inside a link, so a form cannot close or wrap what is around its block. Attributes are read once, in order, so its time grows with the input's length. A form's HTML goes through it; a form that gives only blank text is the default form too.
- HTML of a block of an app's type without a form: `<div data-block-type="...">` around its text, children after it (B25); before, a paragraph. The fixture `html-out/childless-callout-toggle-unknown` changed accordingly.
- `editor-blocks`: `BlockSpec::forms`, `Specs::forms`. `editor-gpui`: a copy's Markdown text is readable through the editor's forms; the typed payload stays lossless. `isonomic-editor`: `Editor::plain_text` and `html` use the forms; `Editor::readable_markdown` behind `extend-preview`; `Forms`, `MOST_FORM_BYTES` and `sanitize_html` in `extend`.
- Not yet (step 8, second part): `BlockSpec::duplicate` on paste and duplicate.
- Tests: `editor-blocks/tests/forms.rs` (readable and lossless Markdown, a form that panics or is too long, HTML through the allow-list and the default `div`, plain text, the allow-list on fixed cases and on every short string of awkward pieces) and the updated HTML export tests.

## 2026-12-09: the table block is designed

- Specification only, no code: `docs/spec/tables.md` (B32 to B35: the table in the model, its replicated form, the added operations, limits), `docs/spec/tables-view.md` (B36 to B39: read rules, selection, keys, undo, the view, grips, menus, commands) and `docs/spec/tables-formats.md` (B40 to B44: formats, copy and paste, compatibility, crates, build plan).
- Changed in the existing specification, to agree with it: the header row and header column are properties of the table, not column settings (B4); the primitive operations gain seven for rows and columns (B5); `Selection` gains `CellText` (B7); a table is one row of the row index per table row, not a single row (B9); B19 points to the cell limits.
- Next: step 0 of B44, which has to be in before 1.0.0 is tagged: `Content` and `Selection` marked `#[non_exhaustive]`, row and column IDs widened to 128 bits.

## 2026-12-09: the guide to adding block types

- `docs/extending.md`: how an app adds block types: a spec and its properties, giving the set to an editor, a view for a type without text and one with text (`BlockCx::text`, `hint`, `frame`, `enter`), commands (`BlockCommand`, `Command::Custom`, handles, menu rows), keys and typed prefixes, faults and limits, data and versions. Its examples are compiled as tests of `isonomic-editor` with `extend-preview` (`ExtendingGuide`), as `docs/api.md`'s are without it; `docs/api.md` points to it. Sections for forms, tunes, declared blocks and the host follow as those land. Part of step 14 of the build plan.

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

Earlier entries: [`status-2026-12-09-m4.md`](status-2026-12-09-m4.md), [`status-2026-12-09-rc6.md`](status-2026-12-09-rc6.md), [`status-2026-12-09-rc5.md`](status-2026-12-09-rc5.md), [`status-2026-12-09-rc4.md`](status-2026-12-09-rc4.md), [`status-2026-12-09-rc3.md`](status-2026-12-09-rc3.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-04.md`](status-2026-12-04.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).
