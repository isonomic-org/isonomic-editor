# Features: Positions and selection

Specification: B7 (positions, selection, islands, order), B5 (anchors), B9 (selection painting, row index). Strategy: [strategy/selection.md](../strategy/selection.md). Test plan: [qa/selection.md](../qa/selection.md). References: [references/selection.md](../references/selection.md).

| ID | Feature or interaction | Status | In our code |
|---|---|---|---|
| SEL-01 | A position is a block ID, a UTF-8 byte offset on a grapheme boundary, and an affinity | done | `Position`, `Affinity` in `crates/editor-model/src/position.rs`; `editor_commands::build::valid` |
| SEL-02 | An invalid position gives an error value, never a panic | done | `valid`, `ordered` return `None`; test `crates/editor-gpui/tests/pointer.rs` (`any_document_takes_every_key_and_click`) |
| SEL-03 | A caret (collapsed text selection) | done | `Selection::caret`, `Selection::is_caret` |
| SEL-04 | A text selection with an anchor and a head, inside one block | done | `Selection::Text`, `Selection::range` |
| SEL-05 | A text selection across blocks, in either direction | done | `build::ordered`, `build::block_ranges`; test `crates/editor-blocks/tests/editing.rs` (`marks_toggle_across_blocks`) |
| SEL-06 | Order of two positions from their paths in the document | done | `ordered` in `crates/editor-commands/src/build.rs`; B9 says paths, not the row tree |
| SEL-07 | Caret affinity at a soft wrap: the caret is drawn on the line that was aimed at | done | `EditorView::head_caret`, `keep_aimed_line` (`crates/editor-gpui/src/motion.rs`); test `crates/editor-gpui/tests/wrap.rs` |
| SEL-08 | Block selection: whole blocks, as a list of IDs | done | `Selection::Blocks`; `build::targets` |
| SEL-09 | Escape lifts a text selection to the blocks it is in | partial | `editor_commands::lift_selection` (`crates/editor-commands/src/blocks.rs`); tests `crates/editor-blocks/tests/block_selection.rs`, `crates/editor-gpui/tests/keyboard.rs`; not yet checked on macOS |
| SEL-10 | Up and Down step a block selection; Shift grows and shrinks it from an anchor that stays | partial | `step_blocks`, `BlockRange`; same tests; not yet checked on macOS |
| SEL-11 | A block selection whose first block is hidden steps from its first block drawn | partial | `step_blocks`; test `a_hidden_first_block_steps_from_the_first_one_drawn` |
| SEL-12 | Select all in steps: the block's text, the block, then more up to the document | done | `editor_commands::select_all` (`structure.rs`); test `select_all_grows_and_blocks_delete` |
| SEL-13 | Select the word at a position (double click) | done | `EditorState::select_word_at` (`crates/editor-gpui/src/moves.rs`); test `clicks_select_words_and_blocks_and_tick_to_dos` |
| SEL-14 | Select the block's text at a position (triple click) | done | `EditorState::select_block_at`; same test |
| SEL-15 | Extend a selection from the keys (Shift with any motion) | done | `Select*` actions in `crates/editor-gpui/src/actions.rs`; `moves.rs` with `extend` |
| SEL-16 | Text selection painted as background ranges inside leaves | done | `crates/editor-gpui/src/nodes.rs`, `surface.rs`; B9 |
| SEL-17 | Block selection painted as a halo around rows | done | `crates/editor-gpui/src/rows.rs` |
| SEL-18 | The caret blinks, and any change shows it again | done | `crates/editor-gpui/src/blink.rs`; test `the_caret_blinks_and_any_change_shows_it_again` |
| SEL-19 | The caret is scrolled into view when it moves | done | `reveal` in `crates/editor-gpui/src/view.rs`, `surface.rs`; test `the_caret_is_scrolled_into_view` |
| SEL-20 | A selection that lands inside a collapsed toggle opens it | partial | `reveal_selection` (`crates/editor-gpui/src/toggle.rs`); not yet checked on macOS |
| SEL-21 | Collapsing a toggle lets go of any selected block it hides | partial | `toggle.rs`; test `crates/editor-gpui/tests/tier_two.rs` |
| SEL-22 | A transaction carries the selection after it; undo and redo restore the selection | done | `Transaction::select`, `Undone` in `crates/editor-store/src/store.rs`; test `undo_walks_back_step_by_step_and_redo_returns` |
| SEL-23 | Anchors: a position that outlives edits, resolved through the store | done | `Store::anchor`, `Store::resolve` (`crates/editor-store/src/anchor.rs`); test `anchors_follow_edits` |
| SEL-24 | The view holds its selection ends as anchors, so remote edits move them | missing | `EditorState` holds a `Selection` of plain positions; after an import it only checks the blocks still exist (`crates/editor-gpui/src/open.rs`). Needed with S1 (M5) |
| SEL-25 | The selection survives a swap of the document (preview to whole) | done | `EditorView::set_state` keeps a selection whose blocks exist; test `crates/editor-gpui/tests/open.rs` |
| SEL-26 | Cell selection inside a table, by row and column ID | missing | `Selection::Cells` exists in the model; nothing makes or draws one. M3 |
| SEL-27 | Islands: a text selection never ends inside a table or column layout it did not start in | missing | M3 |
| SEL-28 | A block with no text (divider, table of contents) can hold the selection as a block | partial | Following a link to such a block selects it (`EditorState::follow_block_link`); arrow keys step over it rather than selecting it |
| SEL-29 | Remote carets and selections drawn as decorations | missing | Presence travels as SDK events (B5); waits on S1 |
| SEL-30 | Visual order selection in bidirectional text | missing | Waits on R4 |
| SEL-31 | Several carets or selections at once | missing | Not in the specification; rule B2.5 says one selection per document view |
| SEL-32 | The selection stays visible, dimmed, when the editor loses focus | missing | Not built; to decide |
