# Status

Newest first.

## 2026-12-09: a turn into with properties that do not fit changes nothing

- `editor_commands::convert_block` gives `None` when the properties it is given do not fit what the target type declares (a value out of a rule's range, or of another type); no block of the selection changes, also those of the target's type already. Pinned by a test; `docs/spec/extension.md` (B24, Turn into) now says so, which it did not before; the code was not changed.
- Test: `editor-blocks/tests/registry.rs` (`a_turn_into_whose_properties_do_not_fit_the_target_changes_nothing`).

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
