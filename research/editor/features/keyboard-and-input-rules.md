# Features: Keyboard and input rules

Specification: B10 (keyboard, submit policy), B6 (input rules, typeahead triggers), B11 (keys in the chrome). The bindings are listed for people in `docs/keys.md`. Strategy: [strategy/keyboard-and-input-rules.md](../strategy/keyboard-and-input-rules.md). Test plan: [qa/keyboard-and-input-rules.md](../qa/keyboard-and-input-rules.md). References: [references/keyboard-and-input-rules.md](../references/keyboard-and-input-rules.md).

"Command" is Command on macOS and Control elsewhere. "Word key" is Option on macOS and Control elsewhere.

| ID | Feature or interaction | Status | In our code |
|---|---|---|---|
| KEY-01 | Bindings declared in one table, in the editor's own key context | done | `crates/editor-gpui/src/actions.rs` (`ui::actions!`, `KeyBinding::new`, `secondary!`, `by_word!`) |
| KEY-02 | Left and Right by grapheme cluster, crossing into the next block at an edge | done | `EditorState::move_horizontally` (`crates/editor-gpui/src/moves.rs`); test `crates/editor-gpui/tests/view.rs` (`arrow_keys_move_within_and_across_blocks`) |
| KEY-03 | Up and Down by drawn line, keeping the horizontal aim, crossing blocks | done | `EditorView::move_vertically` (`crates/editor-gpui/src/motion.rs`) |
| KEY-04 | Home and End to the edge of the drawn line | done | `move_to_line_edge`; tests `home_and_end_stop_at_the_visual_line`, `crates/editor-gpui/tests/wrap.rs` |
| KEY-05 | Word key with Left and Right | done | `move_by_word`; test `crates/editor-gpui/tests/pointer.rs` (`keys_move_by_word_and_to_the_document_edges`) |
| KEY-06 | Start and end of the document (Command-Up, Command-Down on macOS; Control-Home, Control-End elsewhere) | done | `move_to_document_edge`, `DOCUMENT_EDGES`; same test |
| KEY-07 | Shift with every motion extends the selection | done | `Select*` actions |
| KEY-08 | Command-Left and Command-Right as line start and end on macOS | missing | Only Home and End are bound |
| KEY-09 | Page Up and Page Down | missing | Not bound |
| KEY-10 | The platform's text-control keys on macOS (Control-A, Control-E, Control-K and the like) | missing | Not bound; B10 says motion and deletion match the UI library's inputs |
| KEY-11 | Backspace, Delete, and both with the word key | done | `Backspace`, `Delete`, `BackspaceWord`, `DeleteWord`; Option-Backspace works on every platform |
| KEY-12 | Delete to the line's start or end | partial | `DeleteToLineStart`, `DeleteToLineEnd`, `LINE_DELETES`; not yet checked on macOS |
| KEY-13 | Enter, and Shift-Enter | done | `Newline`, `ModifiedNewline`; `EditorView::press_enter` (`crates/editor-gpui/src/keys.rs`) |
| KEY-14 | Tab and Shift-Tab indent and outdent | done | `Indent`, `Outdent` |
| KEY-15 | Mark keys: Command-B, I, U, E, Command-Shift-X, Command-Shift-H | done | `Toggle*` actions; highlight not yet checked on macOS |
| KEY-16 | Command-K opens the link bar | done | `EditLink`; test `crates/editor-gpui/tests/link.rs` |
| KEY-17 | Command-Z and Command-Shift-Z | done | `Undo`, `Redo` |
| KEY-18 | Control-Y as redo off macOS | missing | Not bound |
| KEY-19 | Command-C, X, V and Command-Shift-V | done | `Copy`, `Cut`, `Paste`, `PastePlain`; plain paste not yet checked on macOS |
| KEY-20 | Command-A in steps | done | `SelectAll` |
| KEY-21 | Command-F, Command-G, Command-Shift-G | done | `Find`, `FindNext`, `FindPrevious`, also bound in the search bar's context |
| KEY-22 | Option-Shift-Up and Down move blocks | done | `MoveBlockUp`, `MoveBlockDown`; test `keys_move_blocks_and_turn_them_into_other_types` |
| KEY-23 | Command-Option-0 to 8 turn blocks into other types | done | `TurnInto*`; same test |
| KEY-24 | Command-Enter collapses or opens a toggle | partial | `ToggleCollapsed`; not yet checked on macOS |
| KEY-25 | Escape: close a menu or the search, cancel a block drag, else lift to a block selection | partial | `Cancel`, `EditorView::cancel` (`keys.rs`); not yet checked on macOS |
| KEY-26 | Up, Down and Enter in the block menu; Option-F10 and Left, Right, Enter, Escape in the toolbar | partial | `move_or_step_menu`, `focus_toolbar`, `left_right`; test `crates/editor-gpui/tests/keyboard.rs`; not yet checked on macOS |
| KEY-27 | Bindings a host can change or add to | missing | The table is fixed in `actions.rs`; registration is B6 (M4) |
| KEY-28 | Input rules at the start of a paragraph: `# `, `## `, `### `, `- `, `* `, `1. `, `[] `, `[ ] `, `[x] `, `> `, three backticks, `---` | done | `editor_commands::input_rule`, `RULES` (`crates/editor-commands/src/rules.rs`) |
| KEY-29 | A list item retypes into another kind of list item by a rule | done | `input_rule`, `relist` |
| KEY-30 | Each rule firing is its own undo step; undo gives back the typed characters | done | `Intent::InputRule`; B6 |
| KEY-31 | Backspace right after a rule fired undoes the rule | missing | Backspace at offset 0 unwraps the block instead, which loses the typed prefix |
| KEY-32 | A numbered rule for any start number (`7. `) | missing | Only `1. `; numbering is computed at render and has no start prop |
| KEY-33 | Inline rules that make marks (`**bold**`, `` `code` ``, `~~strike~~`) | missing | Not built |
| KEY-34 | Input rules held to a preset's block types | partial | Compact holds rules to `COMPACT_KINDS` (`crates/editor-gpui/src/preset.rs`); test `crates/editor-gpui/tests/presets.rs`; not yet checked on macOS |
| KEY-35 | Input rules registered by extensions | missing | `RULES` is a constant; M4 |
| KEY-36 | Typeahead trigger `/`: opens at a block's start or after a space, filters as typed, Up, Down, Enter, Escape | done | `menu_trigger`, `menu_query`, `choose_menu_entry` (`crates/editor-commands/src/menu.rs`); tests `the_insert_menu_opens_only_where_it_should`, `the_insert_menu_opens_filters_and_converts` |
| KEY-37 | Other typeahead triggers: `@` mentions, `[[` page links, `:` emoji | missing | Need `Host` and inline atoms in the view (M3) |
| KEY-38 | Submit policy: Enter submits, Shift-Enter splits, an open insert menu still takes Enter | partial | `SubmitPolicy`, `EditorEvent::Submitted`; test `crates/editor-gpui/tests/submit.rs`; not yet checked on macOS |
| KEY-39 | Keys do nothing to the document under ReadOnly; motion, selection and copy still work | partial | `crates/editor-gpui/src/preset.rs`; test `presets.rs`; not yet checked on macOS |
| KEY-40 | Keys reach the editor only when it has focus; fields in the chrome take their own | done | Key contexts for the link bar and the search bar in `actions.rs` |
