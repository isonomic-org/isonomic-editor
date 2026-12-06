# Features: Pointer and drag and drop

Specification: B10 (pointer, drag and drop), B11 (block handle, cursors, links to blocks), B9 (scrolling). The gestures are listed for people in `docs/keys.md`. Strategy: [strategy/pointer-and-drag.md](../strategy/pointer-and-drag.md). Test plan: [qa/pointer-and-drag.md](../qa/pointer-and-drag.md). References: [references/pointer-and-drag.md](../references/pointer-and-drag.md).

| ID | Feature or interaction | Status | In our code |
|---|---|---|---|
| PTR-01 | Click places the caret at the nearest grapheme boundary | done | `EditorView::mouse_down`, `position_at` (`crates/editor-gpui/src/motion.rs`); test `crates/editor-gpui/tests/view.rs` (`the_pointer_places_and_extends_the_selection`) |
| PTR-02 | A click past a line's end lands at that line's end, with the caret drawn on that line | done | Test `crates/editor-gpui/tests/pointer.rs` (`a_click_past_the_end_of_a_line_lands_at_its_end`) |
| PTR-03 | Shift-click extends the selection to the click | done | `mouse_down` with Shift; test `the_pointer_places_and_extends_the_selection` |
| PTR-04 | Double click selects the word | done | `EditorState::select_word_at`; test `clicks_select_words_and_blocks_and_tick_to_dos` |
| PTR-05 | Triple click selects the block's text | done | `EditorState::select_block_at`; same test |
| PTR-06 | Drag selects, within and across blocks | done | `mouse_move`, `end_drag` |
| PTR-07 | A drag held above or below the text keeps scrolling that way | done | `drag_past_edge`; test `a_drag_held_past_the_bottom_keeps_scrolling` |
| PTR-08 | Double-click drag extends by words; triple-click drag by blocks | missing | A drag after a double click extends by character |
| PTR-09 | A click on a to-do's box ticks or unticks it, one undo step | done | `checkbox_at`, `editor_commands::toggle_todo`; same test as PTR-04 |
| PTR-10 | A click on a toggle's triangle collapses or opens it | partial | `crates/editor-gpui/src/toggle.rs`; test `crates/editor-gpui/tests/tier_two.rs`; not yet checked on macOS |
| PTR-11 | A click on a table of contents entry takes the caret to that heading | partial | `crates/editor-gpui/src/contents.rs`; test `tier_two.rs`; not yet checked on macOS |
| PTR-12 | Command-click on a link opens it, for allowed schemes only | done | `crates/editor-gpui/src/link.rs` (web and mail addresses); test `the_command_modifier_and_a_click_open_a_link` |
| PTR-13 | Command-click on a link to a block of this document goes to the block | partial | `EditorState::follow_block_link`, `linked_block`; test `crates/editor-gpui/tests/block_menu.rs`; not yet checked on macOS |
| PTR-14 | A plain click on a link only places the caret | done | `docs/keys.md`; `mouse_down` |
| PTR-15 | Cursors: I-beam on text, pointing hand on every button, row, box, swatch, triangle and entry | done | `EditorView::pointer_cursor`; the component library's helpers; test `crates/editor-gpui/tests/cursor.rs` covers text and the to-do box (the test platform does not report the others) |
| PTR-16 | The pointing hand on a link while Command is held | missing | `pointer_cursor` does not look at links or modifiers |
| PTR-17 | The block handle appears beside the row under the pointer | done | `crates/editor-gpui/src/rows.rs`, `block_menu.rs` |
| PTR-18 | A press on the handle without a drag opens the block menu | done | `press_handle`, `release_handle` (`crates/editor-gpui/src/drag.rs`); test `crates/editor-gpui/tests/block_menu.rs` |
| PTR-19 | Dragging the handle moves the block, or the block selection it is among, with what is nested in them | partial | `drag_blocks`, `editor_commands::move_blocks`; tests `crates/editor-gpui/tests/drag.rs`, `crates/editor-blocks/tests/drop.rs`; not yet checked on macOS |
| PTR-20 | A quarter of a rem of movement turns a press into a drag | partial | `drag.rs`; test `a_block_dragged_by_its_handle_moves_where_it_is_let_go` |
| PTR-21 | A line shows where the blocks would go: before a row, after it, or a level in as first children | partial | `drop_place_at`, `render_drop_line`, `DropPlace`; test `the_top_half_drops_before_and_further_in_drops_inside` |
| PTR-22 | A place inside a dragged block, or under a parent that does not take the types, shows no line and drops nothing | partial | `editor_commands::can_drop`; tests `a_block_cannot_be_dropped_into_itself`, `a_drop_that_changes_nothing_or_cannot_be_made_is_none` |
| PTR-23 | Letting go is one undo step | partial | `Intent` of `move_blocks`; test `a_drop_is_one_undo_step` |
| PTR-24 | Escape while dragging puts the blocks back | partial | `cancel_block_drag`; test `escape_puts_the_blocks_back_and_a_selection_drags_together` |
| PTR-25 | The open hand on the handle, the closed hand while it drags and over the text meanwhile | done | The component library's `grabbable`; `pointer_cursor` |
| PTR-26 | Scrolling while a block drag is held past the top or bottom | missing | Named as not built in `docs/status.md` |
| PTR-27 | A picture of the dragged blocks follows the pointer | missing | Only the line is drawn |
| PTR-28 | Dropping below the last row: after it, or after its top-level block when the pointer is left of its text | partial | `drop_place_at`; B10 |
| PTR-29 | Dragging with a modifier duplicates instead of moving | missing | Not in the specification |
| PTR-30 | Dragging selected text to move it | missing | Not in the specification |
| PTR-31 | Files dropped from outside go to `Host` | missing | `Host` is not defined (B13) |
| PTR-32 | Text or a link dragged in from another app is inserted at the drop point | missing | Not built |
| PTR-33 | Dragging blocks or text out to another app | missing | Not built; needs clipboard flavors (R5) |
| PTR-34 | Wheel and trackpad scrolling, with the first visible row kept put while heights settle | done | The toolkit's list state (B9); `crates/editor-gpui/src/view.rs` |
| PTR-35 | A scrollbar that can be dragged | done | The component library's scrollbar on the owner's scroll handle |
| PTR-36 | A context menu on right click | missing | Not in the specification; to decide |
| PTR-37 | Middle-click paste of the primary selection on Linux | missing | Not built |
| PTR-38 | Hover and press wash on every control in the chrome | done | The component library's states; `docs/status.md` entries of 4 December |
| PTR-39 | Read-only: clicks select and follow links; nothing drags or ticks | partial | `crates/editor-gpui/src/preset.rs`; test `crates/editor-gpui/tests/presets.rs`; not yet checked on macOS |
| PTR-40 | Any click anywhere in any document yields a valid selection | done | Test `any_document_takes_every_key_and_click` (seeded fuzz) |
