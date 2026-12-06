# Features: Clipboard and paste

Specification: B10 (clipboard), B11 (presets), B12, B13, B19. Strategy: [strategy/clipboard-and-paste.md](../strategy/clipboard-and-paste.md). Test plan: [qa/clipboard-and-paste.md](../qa/clipboard-and-paste.md). References: [references/clipboard-and-paste.md](../references/clipboard-and-paste.md).

| ID | Feature or interaction | Status | In our code |
|---|---|---|---|
| CLP-01 | Copy a text selection inside one block as Markdown | done | `EditorState::copy_with_payload` in `crates/editor-gpui/src/clipboard.rs`, `editor_commands::copy_fragment`; test `crates/editor-gpui/tests/view.rs` (`copy_cut_and_paste_carry_formatting`) |
| CLP-02 | Copy a text selection across blocks: the first and last block cut down to the selected text, nesting kept where the parent is selected too | done | `copy_fragment` in `crates/editor-commands/src/paste.rs` |
| CLP-03 | Part of one block copies as text only; it does not carry the block's type | done | `copy_fragment` (the `plain` case) |
| CLP-04 | Copy a block selection, with what is nested in the blocks | done | `copy_fragment` (`Selection::Blocks`); test `crates/editor-gpui/tests/clipboard.rs` (`whole_blocks_paste_from_the_payload_with_fresh_ids`) |
| CLP-05 | Copy with a caret and nothing selected copies nothing and leaves the clipboard as it was | done | `copy_fragment` returns `None` for an empty text range |
| CLP-06 | Cut: copy, then delete the selection as one undo step | done | `EditorState::cut`; `editor_commands::delete_selection` |
| CLP-07 | Typed payload: the fragment as canonical JSON attached to the Markdown text entry | partial | `Copied::item` uses the clipboard's metadata slot; test `crates/editor-gpui/tests/clipboard.rs`. Not yet checked with the macOS clipboard. A custom flavor waits on R5 |
| CLP-08 | Paste reads the typed payload when present, and gives every pasted block a fresh ID | partial | `EditorState::paste_with_payload`, `place_copies` in `crates/editor-commands/src/paste.rs`. Same check on macOS open |
| CLP-09 | A payload that does not read falls back to the Markdown text | partial | `paste_with_payload`; test `a_payload_that_does_not_read_falls_back_to_the_markdown` |
| CLP-10 | The payload keeps what Markdown drops (text color, props, tunes, unknown types) | partial | Test `copy_attaches_the_typed_payload_and_paste_reads_it` (text color). The macOS check is open |
| CLP-11 | Paste Markdown of one childless text block: goes in as text at the caret, with its marks | done | `editor_commands::insert_fragment` (the `single` case); test `crates/editor-blocks/tests/formats.rs` (`pasting_markdown_inserts_text_or_blocks`) |
| CLP-12 | Paste Markdown of several blocks: inserted as blocks after the current one; an empty paragraph under the caret is replaced | done | `insert_fragment`, `place_copies` |
| CLP-13 | Paste over a selection deletes the selection first, in the same transaction | done | `insert_fragment` calls `delete_range` |
| CLP-14 | A paste is one undo step and the caret lands at the end of the last pasted text | done | `Intent::Paste` in `crates/editor-model/src/ops.rs`; `place_copies` returns the caret |
| CLP-15 | Paste as plain text (Command-Shift-V): no Markdown read, one paragraph per line | partial | `EditorState::paste_plain`, `editor_formats::from_plain_text`; tests `crates/editor-formats/tests/plain.rs`, `crates/editor-gpui/tests/clipboard.rs`. Not yet checked on macOS |
| CLP-16 | A paste larger than the paste limit (16 MiB) is refused whole | done | `paste` and `paste_plain` compare with `Limits::paste_bytes`; nothing tells the user |
| CLP-17 | Per-block and per-document limits hold for pasted content (blocks, depth, text per block) | done | `Document::apply` refuses; `from_plain_text` leaves out lines over the limit (`crates/editor-formats/tests/plain.rs`) |
| CLP-18 | A Compact editor holds a paste to the types it offers | partial | `editor_commands::restrict_fragment`; tests `crates/editor-blocks/tests/drop.rs`, `crates/editor-gpui/tests/presets.rs`. Not yet checked on macOS |
| CLP-19 | A ReadOnly editor copies and refuses cut and paste | partial | `crates/editor-gpui/src/preset.rs`; test `a_read_only_editor_selects_and_changes_nothing` |
| CLP-20 | A paste that lands in a collapsed toggle opens it | partial | `crates/editor-gpui/src/toggle.rs`; test `whatever_selects_hidden_text_opens_its_toggle` in `crates/editor-gpui/tests/tier_two.rs` |
| CLP-21 | Paste of several blocks in the middle of a block splits it and joins the first and last pasted block to the text on each side | missing | Today the blocks go after the current block and the text is not split |
| CLP-22 | Paste into a code block stays plain: no marks, no block types, new lines kept | partial | A one-block paste goes in as text (`insert_fragment`); no test says what happens to its marks in plain content. Several lines become blocks after the code block instead of lines in it |
| CLP-23 | Paste a web address over selected text makes it a link | missing | `editor_commands::set_link` exists; the paste path does not use it |
| CLP-24 | Paste a bare web address as a link, or offer a bookmark | missing | Needs autolink, and `Host` for bookmarks (M3) |
| CLP-25 | HTML flavor written on copy | missing | `editor_formats::to_html` exists; the clipboard has no HTML flavor (R5) |
| CLP-26 | HTML read on paste through an allow-list | missing | No HTML reader; waits on R5 |
| CLP-27 | Paste images as image blocks through `Host` | missing | `Host` is not defined (B13) |
| CLP-28 | Paste or drop files through `Host` | missing | `Host`; FEATURES 71 and 76 |
| CLP-29 | Paste into table cells, and a cell range copied as a table | missing | Tables are M3 |
| CLP-30 | Copy inline atoms (mention, date) and paste them back whole | partial | Atoms survive JSON and Markdown (`unknown_blocks_and_atoms_survive_every_format`); none can be inserted from the view; plain text drops them |
| CLP-31 | Middle-click paste of the primary selection on Linux | missing | Not bound |
| CLP-32 | Telling the user when a paste was refused or cut down | missing | Refusal is silent today |
