# Status

Newest first.

## 2026-12-09: extension API, step 13: the manifest reader

- `editor_blocks::read_manifest(text)`: a declared block (B30) from its manifest, a JSON object of format `MANIFEST_FORMAT` (1) at an `API_LEVEL` (1): `type`, `version`, `content` (`inline`, `plain`, `none`), `children` (`any`, `none` or a list of types), `enter`, `props` (name, type, default, and a rule: `range`, `max_bytes`, `one_of`, `items`), `menu` (title, keywords, properties) and `markdown` (`fence`, the lossless default, or `text`, the block's text in readable Markdown). The result, `DeclaredSpec`, is a `BlockSpec` checked as registration checks it, so one that reads registers.
- It is given the text and opens nothing. Refused, with the fault named (`ManifestError`): text over 64 KiB (`MOST_MANIFEST_BYTES`) or nested past 16 levels, not one JSON object, a field missing or wrong or unknown, a format or level above this reader's, a type that is not an app's name or that registration refuses, and B27's counts (children types, menu rows, titles, properties). The strings a spec hands out for the life of the program are kept only for a manifest that reads whole.
- Not yet: `tunes` in a manifest (it comes with the tune registry).
- `isonomic-editor`, behind `extend-preview`: `read_manifest`, `DeclaredSpec`, `ManifestError`, `API_LEVEL`, `MOST_MANIFEST_BYTES`.
- Tests: `editor-blocks/tests/manifests.rs` over 18 fixtures in `corpus/fixtures/manifests` (good manifests, damaged ones, one over each limit, ones at a higher level), and odd short texts.

## 2026-12-09: extension API, step 8, first part: readable forms

- `editor-formats`: `Forms` (`markdown`, `html`, `plain`, each given a `BlockRef`, for one block without its children), `FormSet` (by type, cheap to clone), `MarkdownMode` (`Lossless`, the default, and `Readable`), `to_markdown_with`, `to_html_with`, `to_plain_text_with`, `MOST_FORM_BYTES` (1 MiB). A form is called behind a catch of the unwind; a panic, nothing, or more than the limit gives the default form. Readable Markdown writes the form's lines indented to the block's depth, a blank line after, then the block's children; it is not read back as the block. Lossless Markdown is what it was.
- `sanitize_html`: the allow-list for markup from elsewhere. It keeps a fixed set of tags (paragraphs, headings, lists, quotes, code, tables, inline marks) with no attributes, and `a` with an `href` of an allowed scheme (`https`, `http`, `mailto`), escaped. It leaves out every other tag and attribute, comments and declarations, and what scripts, styles, frames and templates hold. Text is escaped, entities kept. Its output is balanced: it closes only tags it opened, closes what is still open at the end, and opens no link inside a link, so a form cannot close or wrap what is around its block. Attributes are read once, in order, so its time grows with the input's length. A form's HTML goes through it; a form that gives only blank text is the default form too.
- HTML of a block of an app's type without a form: `<div data-block-type="...">` around its text, children after it (B25); before, a paragraph. The fixture `html-out/childless-callout-toggle-unknown` changed accordingly.
- `editor-blocks`: `BlockSpec::forms`, `Specs::forms`. `editor-gpui`: a copy's Markdown text is readable through the editor's forms; the typed payload stays lossless. `isonomic-editor`: `Editor::plain_text` and `html` use the forms; `Editor::readable_markdown` behind `extend-preview`; `Forms`, `MOST_FORM_BYTES` and `sanitize_html` in `extend`.
- Not yet (step 8, second part): `BlockSpec::duplicate` on paste and duplicate.
- Tests: `editor-blocks/tests/forms.rs` (readable and lossless Markdown, a form that panics or is too long, HTML through the allow-list and the default `div`, plain text, the allow-list on fixed cases and on every short string of awkward pieces) and the updated HTML export tests.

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
