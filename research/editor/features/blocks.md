# Features: Standard blocks

Specification: B4 (model), B6 (standard blocks, tunes), B8 (commands, normalization), B9 (rows, toggles), B11 (chrome). Strategy: [strategy/blocks.md](../strategy/blocks.md). Test plan: [qa/blocks.md](../qa/blocks.md). References: [references/blocks.md](../references/blocks.md).

Lists have their own file ([features/lists.md](lists.md)), as do tables and embeds.

| ID | Feature or interaction | Status | In our code |
|---|---|---|---|
| BLK-01 | Paragraph: rich text, any children | done | `standard()` in `crates/editor-blocks/src/lib.rs`; the registry's default kind |
| BLK-02 | Heading, one type with `level` 1 to 3 | done | `kinds::HEADING` with a `level` prop; menu entries per level |
| BLK-03 | Heading from `# `, `## `, `### ` and Command-Option-1, 2, 3 | done | `crates/editor-commands/src/rules.rs`; `TurnIntoHeading1..3` in `crates/editor-gpui/src/blocks.rs` |
| BLK-04 | Enter at the end of a heading starts a paragraph, not a heading | done | `split_block` in `crates/editor-commands/src/structure.rs` continues only list kinds |
| BLK-05 | Enter at the start of a block with text puts an empty block above and keeps the block's ID with its text | done | `split_block`, the `start.offset == 0` branch |
| BLK-06 | Enter or Backspace in an empty heading or quote at the top level makes it a paragraph | done | `split_block`, `to_paragraph`; test `backspace_at_the_start_unwraps_before_it_joins` |
| BLK-07 | Quote: rich text, any children, `> ` rule, Command-Option-7 | done | `kinds::QUOTE`; `rules.rs`; `TurnIntoQuote` |
| BLK-08 | Quote bar joined across the rows of one quote and its children | partial | The bar draws per row (`crates/editor-gpui/src/rows.rs`); joining across children not checked by hand |
| BLK-09 | Divider: no text, from `---` and the insert menu | done | `kinds::DIVIDER`; test `a_divider_from_the_menu_replaces_an_empty_block_or_follows_a_full_one` |
| BLK-10 | A document never ends in a block without text | done | `normalize` in `crates/editor-commands/src/normalize.rs` appends a paragraph |
| BLK-11 | A block without text is selected and deleted as a block | done | `follow_block_link` selects it; Backspace before it removes it (`structure.rs`) |
| BLK-12 | Code block: plain text, ```` ``` ```` rule, Command-Option-8 | done | `kinds::CODE`, `Content::Plain` |
| BLK-13 | Enter inside a code block inserts a line break | done | `split_block`, the `Content::Plain` branch |
| BLK-14 | Leaving a code block from the keyboard (Enter on a last empty line, or a key) | missing | Enter always inserts a line break; Down from the last line is the only way out |
| BLK-15 | Tab inside a code block indents the code | missing | Tab runs `indent` on the block (`crates/editor-gpui/src/keys.rs`) |
| BLK-16 | Code block language: a button above the code, a list of sixteen | partial | `crates/editor-gpui/src/code.rs`, `editor_commands::set_prop`; test `crates/editor-gpui/tests/code_language.rs`; not checked on macOS |
| BLK-17 | Code colored by its language | missing | `docs/FEATURES.md` 47: not yet colored |
| BLK-18 | Copy button and line wrap setting on a code block | missing | Not built |
| BLK-19 | Callout: `icon` prop, muted background, icon before the text | partial | `crates/editor-gpui/src/contents.rs` `callout`; test `a_toggle_heading_and_a_callout_draw_their_text` |
| BLK-20 | Change a callout's icon from the view | missing | `docs/status.md`: not built |
| BLK-21 | A callout's background around its children | missing | Children draw under it, outside the background (`docs/FEATURES.md` 48) |
| BLK-22 | Toggle: one type with `level` 0, and 1 to 3 as a toggle heading | partial | `tier_two()` in `crates/editor-blocks/src/lib.rs`; not checked on macOS |
| BLK-23 | Collapse and open with the triangle and Command-Enter | partial | `crates/editor-gpui/src/toggle.rs` `toggle_collapsed`, `disclosure` |
| BLK-24 | The caret steps over hidden rows; a selection put inside opens the toggle | partial | `visible_order`, `reveal_selection`; test `whatever_selects_hidden_text_opens_its_toggle` |
| BLK-25 | Collapsed state belongs to the view: not saved, undone or synced | partial | `toggle.rs`; specification B9 |
| BLK-26 | A collapsed toggle turned into another kind shows its children | partial | Test `a_collapsed_toggle_turned_into_another_kind_shows_its_children` |
| BLK-27 | Collapsed state remembered per person across sessions | missing | Every toggle starts open (B9) |
| BLK-28 | Table of contents: lists headings and toggle headings by level | partial | `editor_commands::outline`; `contents.rs` `table_of_contents`; test `the_outline_lists_headings_in_order_with_their_levels` |
| BLK-29 | Pressing a contents entry takes the caret to the heading, opening toggles | partial | `go_to_block`; test `a_contents_entry_opens_the_toggle_around_its_heading` |
| BLK-30 | Turn into another type, keeping the block's ID, text and children | done | `convert_block` (`Op::SetKind`); block menu and Command-Option keys |
| BLK-31 | Turn into for a multi-block selection | done | `convert_block` runs over `targets` |
| BLK-32 | Turning rich text into code and back: what happens to marks | partial | `Op::SetKind` across content kinds; no test names the marks' fate |
| BLK-33 | Duplicate blocks with what is nested, fresh IDs, one undo step | done | `duplicate_blocks`; test `a_duplicate_carries_what_is_nested_and_undoes_in_one_step` |
| BLK-34 | Move up and down among siblings, Option-Shift-Up and Down | done | `move_up`, `move_down`; `crates/editor-gpui/src/blocks.rs`. `shift` moves the first selected block only |
| BLK-35 | Delete from the block menu or Backspace on a block selection | done | `crates/editor-gpui/src/block_menu.rs`; test `select_all_grows_and_blocks_delete` |
| BLK-36 | Placeholder: the paragraph's invitation, the type's name for other text types | done | `hint_for`; test `an_empty_block_of_any_text_type_says_what_it_is` |
| BLK-37 | Unknown block types kept intact through load, edit, save and every format | done | Test `unknown_blocks_and_atoms_survive_every_format` |
| BLK-38 | Unknown block types drawn as a generic placeholder block | partial | Drawn as text (`crates/editor-gpui/src/nodes.rs`), not as a placeholder |
| BLK-39 | Child policy: an illegal child is lifted out, never deleted | done | `normalize`, `misplaced`; test `structure_commands_respect_the_schema` |
| BLK-40 | Prop schema with typed defaults; `set_prop` takes only declared props | done | `crates/editor-model/src/schema.rs`; test `set_prop_takes_only_a_declared_property_of_its_type` |
| BLK-41 | Prop migration by schema version | missing | No version is kept with the props (`docs/status.md`) |
| BLK-42 | Tunes stored on every block and serialized | partial | `Block::tunes`; no tune is defined |
| BLK-43 | Alignment, background color and anchor tunes in the block menu | missing | No tunes shown (`docs/FEATURES.md` 82) |
| BLK-44 | Markdown for each standard block; a fenced fallback for types with no Markdown form | done | `crates/editor-formats/src/markdown.rs`; test `the_new_blocks_round_trip_through_markdown_and_json` |
| BLK-45 | Heading levels 4 to 6 | missing | Not in the specification; Markdown import maps them to level 3 or text (to check) |
