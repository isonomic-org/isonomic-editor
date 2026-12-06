# Features: Chrome and presets

Specification: B11, B10 (submit policy), B6 (typeahead triggers, tunes), B13. Strategy: [strategy/chrome.md](../strategy/chrome.md). Test plan: [qa/chrome.md](../qa/chrome.md). References: [references/chrome.md](../references/chrome.md).

| ID | Feature or interaction | Status | In our code |
|---|---|---|---|
| CHR-01 | Insert menu opens on `/` at the start of a rich text block or after white space | done | `editor_commands::menu_trigger` in `crates/editor-commands/src/menu.rs`; `open_menu_if_triggered` in `crates/editor-gpui/src/menu.rs`; test `the_insert_menu_opens_filters_and_converts` in `crates/editor-gpui/tests/view.rs` |
| CHR-02 | Insert menu filters as the query is typed, and closes when the caret leaves, the trigger is removed or the query passes 40 characters | done | `menu_query`, `LONGEST_QUERY`; `follow_menu` |
| CHR-03 | Insert menu: Up and Down step around the ends, Enter chooses, Escape closes and keeps what was typed | done | `step_menu`, `choose_menu_entry`, `close_menu`; `docs/keys.md` |
| CHR-04 | Insert menu: hover wash and a click on an entry chooses it | done | `render_menu` in `crates/editor-gpui/src/menu.rs` |
| CHR-05 | Choosing an entry removes the typed query, converts an empty paragraph in place or inserts after, as one undo step | done | `editor_commands::choose_menu_entry`, `insert_block` in `crates/editor-commands/src/paste.rs` |
| CHR-06 | Insert menu stays inside the window | done | `menu_bounds`; test `the_insert_menu_stays_inside_the_window` |
| CHR-07 | Insert menu grouped by section, with icons, descriptions and shortcut hints | missing | FEATURES 79: not grouped |
| CHR-08 | Insert menu extensible: entries registered by block types and hosts | missing | Entries are a fixed list held to the preset (`EditorState::offered`); the registry of B6 is M4 |
| CHR-09 | Insert menu fuzzy matching, aliases, and an empty state when nothing matches | missing | The filter is a plain match on the title |
| CHR-10 | Other typeahead triggers: `@` mentions, `[[` page links, `:` emoji | missing | Need `Host` (FEATURES 89) |
| CHR-11 | Block handle beside each row, with the open hand, hover and press | done | `handle`, `row_with_handle` in `crates/editor-gpui/src/block_menu.rs`; test `the_handle_selects_its_block_and_opens_the_menu` |
| CHR-12 | A press on the handle without a drag selects the block and opens the block menu; with a drag it moves blocks | partial | `crates/editor-gpui/src/drag.rs`; tests `crates/editor-gpui/tests/drag.rs`. Not yet checked on macOS (FEATURES 70) |
| CHR-13 | Block menu: turn into (types of the document's own registry that hold text) | done | `turn_into_entries`, `block_menu_rows`; test `the_menu_offers_the_types_of_the_documents_own_registry` |
| CHR-14 | Block menu: duplicate, move up, move down, delete | done | `BlockAction`; test `the_menu_turns_duplicates_moves_and_deletes` |
| CHR-15 | Block menu: copy link to block (`#block-` and 32 hex digits) | partial | `block_link`; test `copy_link_puts_a_link_to_the_block_on_the_clipboard`. FEATURES 82 |
| CHR-16 | Following a link to a block: toggles around it open, caret to its start | partial | `EditorState::follow_block_link`; test `a_link_to_a_block_goes_to_it` |
| CHR-17 | Block menu: tunes (alignment, background, and others any block can carry) | missing | No tune is defined (FEATURES 9, 82) |
| CHR-18 | Block menu moves with Up and Down around the ends; Enter does the row | partial | `step_block_menu`; test `the_block_menu_moves_with_the_arrows_and_enter_does_the_row` in `crates/editor-gpui/tests/tier_two.rs`. Not yet checked on macOS |
| CHR-19 | Block menu closes on Escape, on a click outside, and after an action | done | `close_block_menu`; `docs/keys.md` |
| CHR-20 | Block menu for a block selection acts on every selected block | partial | The handle picks up the selection it is among for a drag; the menu's actions use `editor_commands::targets` |
| CHR-21 | Add button beside the handle that inserts a block below and opens the insert menu | missing | Not built |
| CHR-22 | Format toolbar floats over a text selection and nowhere else | done | `render_format_toolbar` in `crates/editor-gpui/src/toolbar.rs`; test `the_toolbar_floats_over_selected_text_only` |
| CHR-23 | Toolbar buttons: bold, italic, underline, strike, code, highlight, color, link; each shows as on when the selection has it | done | `FORMAT_BUTTONS`; test `the_toolbar_marks_and_links` |
| CHR-24 | Toolbar color row: None and six theme colors; a swatch is on only when all of the selection has it | partial | `crates/editor-gpui/src/colors.rs`; tests `crates/editor-gpui/tests/color.rs`. Not yet checked on macOS |
| CHR-25 | Toolbar takes the keys on Option-F10; Left, Right, Enter, Escape; into the color row too; the focused button is marked | partial | `FocusToolbar`; test `the_toolbar_takes_the_keys_and_gives_them_back` in `crates/editor-gpui/tests/keyboard.rs` |
| CHR-26 | Toolbar turn-into control and alignment | missing | Not built |
| CHR-27 | Link bar: Command-K opens it for the selection, the link under the caret, or the word | done | `link_target`, `open_link_bar` in `crates/editor-gpui/src/link.rs`; test `the_link_bar_links_changes_and_unlinks` |
| CHR-28 | Link bar: Enter sets, an empty address removes, Escape closes and changes nothing | done | `link_typed`, `close_link_bar` |
| CHR-29 | Command-click opens a link only for web and mail addresses | done | `openable`; test `only_web_and_mail_addresses_open` |
| CHR-30 | Link hover preview with open, edit and remove | missing | Not built |
| CHR-31 | Placeholder in an empty block with the caret in it: the paragraph's invitation, the type's name elsewhere | done | `hint_for` in `crates/editor-gpui/src/nodes.rs`; test `an_empty_block_of_any_text_type_says_what_it_is` in `crates/editor-gpui/tests/empty.rs` |
| CHR-32 | Code block language button and list of sixteen languages; one undo step | partial | `crates/editor-gpui/src/code.rs`, `editor_commands::set_prop`; tests `crates/editor-gpui/tests/code_language.rs`. Not yet checked on macOS |
| CHR-33 | Callout icon picker | missing | The icon is a prop with no control (FEATURES 48) |
| CHR-34 | Table grips for rows and columns | missing | M3 (FEATURES 90) |
| CHR-35 | Mention and page-link pickers fed by `Host` | missing | `Host` not defined (FEATURES 89) |
| CHR-36 | Preset Document | partial | `Preset::Document` in `crates/editor-gpui/src/preset.rs` |
| CHR-37 | Preset Compact: `COMPACT_KINDS` in the menu, keys, input rules and paste; no handle or block menu; Enter submits | partial | `Preset::offers`, `offered`, `offers_tx`; tests `crates/editor-gpui/tests/presets.rs` |
| CHR-38 | Compact grows with its text | missing | FEATURES 91 |
| CHR-39 | Preset ReadOnly: selectable and copyable; no edits, undo, redo, handle, menus, toolbar or language list | partial | Test `a_read_only_editor_selects_and_changes_nothing` |
| CHR-40 | Submit policy: Enter sends `EditorEvent::Submitted`, Shift-Enter splits, an open insert menu still takes Enter | partial | `SubmitPolicy::Submit`; test `crates/editor-gpui/tests/submit.rs` |
| CHR-41 | Chrome replaceable or hidden per preset by the host | partial | Presets hide chrome; a host cannot supply its own menu or toolbar element yet |
| CHR-42 | Explicit cursor on every interactive element | done | FEATURES 92; test `crates/editor-gpui/tests/cursor.rs`. The test platform does not report the cursor an element sets on most controls |
| CHR-43 | Only one popover at a time; opening one closes the others | partial | Escape closes in order (`Cancel` in `crates/editor-gpui/src/keys.rs`); no test states the rule for every pair |
| CHR-44 | Popovers follow their anchor on scroll and flip when there is no room | partial | The insert menu is held inside the window; the toolbar and block menu are placed from row geometry; flipping is not tested |
| CHR-45 | Chrome exposed to assistive technology (menu and toolbar roles, the active row announced) | missing | M6 |
