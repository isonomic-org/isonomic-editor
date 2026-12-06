# Features: IME and text input

Specification: B10 (IME), B7 (UTF-16 only at the IME boundary), B5 (one composition is one undo step), B22 (IME regressions). Strategy: [strategy/ime.md](../strategy/ime.md). Test plan: [qa/ime.md](../qa/ime.md). References: [references/ime.md](../references/ime.md).

docs/FEATURES.md counts all of this as one feature (67), partial: built, not yet verified on macOS with Japanese, Chinese and Korean. The rows below split it.

| ID | Feature or interaction | Status | In our code |
|---|---|---|---|
| IME-01 | The view is registered as the platform's text input target while it has focus | done | `ElementInputHandler`, `window.handle_input` in `crates/editor-gpui/src/surface.rs`; `impl EntityInputHandler for EditorView` in `crates/editor-gpui/src/input.rs` |
| IME-02 | Committed text from the platform is inserted at the selection | done | `replace_text_in_range`; `EditorView::replace` |
| IME-03 | Marked (composing) text is inserted in place and replaced on every update | partial | `replace_and_mark_text_in_range`, `EditorState::set_composing`; test `crates/editor-gpui/tests/view.rs` (`platform_text_input_composes_in_place`); not verified with a real input method |
| IME-04 | The marked range is reported to the platform | partial | `marked_text_range`; same test |
| IME-05 | The selection inside the marked text (the clause the input method is on) is honoured | partial | `new_selected_range` in `replace_and_mark_text_in_range`; no test of its own |
| IME-06 | Cancelling a composition leaves no marked text | partial | `unmark_text` clears the marked state; whether the text is removed when the platform cancels with an empty string goes through `replace` and `backspace`; not verified by hand |
| IME-07 | A whole composition is one undo step, and what is typed next is its own step | done | `Store::join_next` in `replace`; same test |
| IME-08 | UTF-16 ranges from the platform are converted to UTF-8 bytes at this boundary only | done | `to_utf16`, `from_utf16` in `crates/editor-gpui/src/units.rs` with its unit test `conversions_round_trip_and_clamp` |
| IME-09 | Ranges are relative to the text of the block that holds the caret | done | `head_text`; doc comment on the `EntityInputHandler` impl |
| IME-10 | The platform can read text around the caret (`text_for_range`) and the selection (`selected_text_range`), with the reversed flag | done | `input.rs`; same test |
| IME-11 | Composition is confined to one leaf | partial | `composing` is `(BlockId, Range)` and is used only when the head is in that block; a caret moved to another block mid composition is not tested |
| IME-12 | The candidate window is placed from leaf geometry | partial | `bounds_for_range` returns a one-pixel-wide box at the range's start with the leaf's line height; the range's real width and a range on a later wrapped line are not reported |
| IME-13 | The platform can ask which character is under a point | partial | `character_index_for_point`, only inside the head's block |
| IME-14 | Marked text is drawn as marked (underlined, the active clause thicker) | missing | `composing` is not read by `nodes.rs` or `surface.rs`; R2 (decoration styles) is met, so nothing external blocks it |
| IME-15 | Input rules and the insert menu do not fire on text that is still marked | partial | Rules run from `EditorState::insert_text`, which `replace` calls for marked text too; needs a guard and a test. See strategy |
| IME-16 | Editor key bindings do not act while a composition is open (Enter, arrows, Escape, Backspace, Tab) | partial | Left to the UI framework, which offers keys to the input method first; not verified per platform |
| IME-17 | A remote edit during a composition does not break it | missing | The marked range is plain offsets; it needs anchors (SEL-24) and S1 |
| IME-18 | Dead keys (accent, then letter) | partial | They arrive as marked text then a commit through the same path; not verified by hand |
| IME-19 | The system emoji and symbol picker inserts at the caret | partial | Arrives as `replace_text_in_range`; not verified by hand |
| IME-20 | Dictation and other platform text services (replace a range that is not the selection) | partial | `replace` takes an explicit range and selects it first; not verified by hand |
| IME-21 | Press-and-hold accent menu on macOS | partial | Arrives as a replacement of the range before the caret; not verified by hand |
| IME-22 | Reconversion: the platform asks to turn committed text back into marked text | missing | Nothing handles it beyond `text_for_range`; to decide whether it is in scope |
| IME-23 | Read-only: the view accepts no platform text | partial | `EditorState` refuses transactions when read-only (`state.rs`); the input handler is still registered, so an input method may open and then be ignored |
| IME-24 | Composition in a code block (plain content) | partial | Same path with `InlineText::plain`; not verified by hand |
| IME-25 | Composition on Linux input method frameworks, both backends | partial | Depends on the UI framework's Linux input support; not verified by hand |
| IME-26 | A manual script for Japanese, Chinese and Korean, run at every milestone | missing | B22 asks for it; [qa/ime.md](../qa/ime.md) is the proposed script |
