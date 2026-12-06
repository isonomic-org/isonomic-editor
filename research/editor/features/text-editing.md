# Features: Text editing

Specification: B5 (primitive operations, undo), B8 (commands, leaving containers), B10 (keyboard). Strategy: [strategy/text-editing.md](../strategy/text-editing.md). Test plan: [qa/text-editing.md](../qa/text-editing.md). References: [references/text-editing.md](../references/text-editing.md).

| ID | Feature or interaction | Status | In our code |
|---|---|---|---|
| TXT-01 | Type text at a caret; it takes the marks at the caret | done | `editor_commands::insert_text` (`crates/editor-commands/src/text.rs`), one `ReplaceText` on the hot path; test `crates/editor-blocks/tests/editing.rs` (`a_document_can_be_written_with_the_keyboard_alone`) |
| TXT-02 | Type over a selection inside one block | done | `insert_text` with a range; test `typing_over_a_selection_replaces_it` |
| TXT-03 | Type over a selection that spans blocks | done | `insert_text` through `build::delete_range`; test `deleting_across_blocks_keeps_what_lies_past_the_selection` |
| TXT-04 | A typing run is one undo step | done | `Intent::Typing` coalesced in `crates/editor-store/src/store.rs`; test `crates/editor-store/tests/store.rs` (`typing_coalesces_into_one_undo_step`) |
| TXT-05 | Backspace and Delete remove one grapheme cluster | done | `delete_backward`, `delete_forward` with `Unit::Grapheme`; `prev_grapheme`, `next_grapheme` in `editor-model`; test `crates/editor-model/tests/model.rs` |
| TXT-06 | Delete a word backward or forward | done | `Unit::Word`, `prev_word`, `next_word`; bound in `crates/editor-gpui/src/actions.rs` (`BackspaceWord`, `DeleteWord`) |
| TXT-07 | Delete to the start or end of the line as drawn | partial | `EditorView::delete_to_line_edge` (`crates/editor-gpui/src/lines.rs`); test `crates/editor-gpui/tests/lines.rs`; not yet checked on macOS |
| TXT-08 | Delete a text selection, within or across blocks | done | `delete_selection`, `build::delete_range`; test `deleting_across_blocks_keeps_what_lies_past_the_selection` |
| TXT-09 | Delete a block selection; the caret goes to the block before | done | `delete_selection` on `Selection::Blocks`; test `select_all_grows_and_blocks_delete` |
| TXT-10 | Enter splits a block at the caret; the tail goes to a new block | done | `editor_commands::split_block` (`crates/editor-commands/src/structure.rs`); test `split_then_backspace_restores_the_block` |
| TXT-11 | Enter at the start of a block with text puts an empty block above; the text keeps its block and ID | done | `split_block`, the `start.offset == 0` branch |
| TXT-12 | Enter in a list item or to-do continues the list; elsewhere the new block is a paragraph | done | `split_block`, `continues` |
| TXT-13 | Enter in a block with children puts the tail in as its first child | done | `split_block`, the `has_children` branch, held to the child policy |
| TXT-14 | Enter in a code block inserts a newline | done | `split_block`, the `Content::Plain` branch, `Intent::Typing` |
| TXT-15 | Enter or Backspace in an empty nested block lifts it one level | done | `split_block` with `lift`; `join_backward`; spec B8 "Leaving containers" |
| TXT-16 | Enter or Backspace in an empty heading, quote or list item at the top level makes it a paragraph | done | `split_block` with `to_paragraph`; test `backspace_at_the_start_unwraps_before_it_joins` |
| TXT-17 | Backspace at a block's start joins it with the block before | done | `join_backward`; test `split_then_backspace_restores_the_block` |
| TXT-18 | Delete at a block's end joins the block after into it | done | `join_forward` |
| TXT-19 | A soft line break inside a paragraph (Shift-Enter that does not split) | missing | Shift-Enter is `ModifiedNewline` and splits (`crates/editor-gpui/src/keys.rs`); the model has no line-break rule for rich text. To decide (strategy) |
| TXT-20 | Convert a block to another type, keeping its ID, text and children | done | `convert_block`; keys in `actions.rs` (`TurnInto*`); test `crates/editor-gpui/tests/view.rs` (`keys_move_blocks_and_turn_them_into_other_types`) |
| TXT-21 | Tab and Shift-Tab indent and outdent the selected blocks | done | `indent`, `outdent`; test `structure_commands_respect_the_schema` |
| TXT-22 | A literal tab character typed in a code block | missing | Tab is bound to `Indent` in every block (`actions.rs`) |
| TXT-23 | Joining across a block with no text (a divider) selects or removes it first | partial | `join_backward` removes or steps over; no test names the case; to check against the specification |
| TXT-24 | Typed text is held to the per-block limit of 1 MiB | done | `Limits::text_bytes` (`crates/editor-model/src/limits.rs`), enforced in the store; test `limits_degrade_on_load` covers load, typing past the limit has no test of its own |
| TXT-25 | Read-only refuses every edit | partial | `EditorState::set_preset(Preset::ReadOnly)`; test `crates/editor-gpui/tests/presets.rs`; not yet checked on macOS |
| TXT-26 | Smart typography as typed (quotes, dashes, ellipsis) | missing | Not in the specification; would be input rules (B6) |
| TXT-27 | Automatic links as typed or pasted (a bare address becomes a link) | missing | Not built; `set_link` exists for the link bar only |
| TXT-28 | Overtype, transpose and other system text commands | missing | Not in the specification; the UI framework's key contexts would carry them |
