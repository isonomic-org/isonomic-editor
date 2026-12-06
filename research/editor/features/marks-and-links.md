# Features: Marks and links

Specification: B4 (marks), B5 (inline atoms under a mark), B10 (keyboard), B11 (toolbar, link bar, colors). Strategy: [strategy/marks-and-links.md](../strategy/marks-and-links.md). Test plan: [qa/marks-and-links.md](../qa/marks-and-links.md). References: [references/marks-and-links.md](../references/marks-and-links.md).

| ID | Feature or interaction | Status | In our code |
|---|---|---|---|
| MRK-01 | Bold on a selection, from Command-B and the toolbar | done | `editor_commands::toggle_mark` (`crates/editor-commands/src/marks.rs`); key in `crates/editor-gpui/src/actions.rs`; test `crates/editor-gpui/tests/toolbar.rs` |
| MRK-02 | Italic, Command-I | done | Same command; `MarkKind::Italic` in `crates/editor-model/src/marks.rs` |
| MRK-03 | Underline, Command-U | done | Same command; Markdown writes `<u>` (`crates/editor-formats/src/markdown.rs`) |
| MRK-04 | Strike, Command-Shift-X | done | Same command; key `ToggleStrike` |
| MRK-05 | Inline code, Command-E | done | Same command; key `ToggleCode` |
| MRK-06 | Toggle rule: the mark is taken away only when all of the selected text has it | done | `selection_has` and `covers` in `crates/editor-commands/src/marks.rs` |
| MRK-07 | A mark toggled over a selection that spans blocks | done | `marked_ranges`; test `marks_toggle_across_blocks` in `crates/editor-blocks/tests/editing.rs` |
| MRK-08 | Blocks without rich text (code, divider) inside a selection are skipped | done | `marked_ranges` keeps only `Content::Inline` |
| MRK-09 | Pending marks at a caret, for what is typed next | done | `docs/FEATURES.md` 63; `crates/editor-gpui/src/state.rs` |
| MRK-10 | Typing at a mark's trailing edge extends it (bold, italic, underline, strike, highlight, color) | done | `MarkKind::expands`, `Marks::expanding` |
| MRK-11 | Link and inline code do not extend at the trailing edge | done | `MarkKind::expands` is false for `Code` and `Link` |
| MRK-12 | Marks that exclude one another (inline code excluding the rest) | missing | The specification asks each mark to declare what it excludes (B4); no exclusion in `crates/editor-model/src/marks.rs` |
| MRK-13 | Link a selection through the link bar | done | `editor_commands::set_link`; `crates/editor-gpui/src/link.rs`; test `crates/editor-gpui/tests/link.rs` |
| MRK-14 | Command-K at a caret opens the bar for the link it is in, else the word it is in | done | `crates/editor-gpui/src/link.rs`; `docs/keys.md` |
| MRK-15 | Change a link's address; an empty address removes the link | done | `set_link(.., None)`; test `the_link_bar_links_changes_and_unlinks` |
| MRK-16 | Command-click opens a link, for allowed schemes only (web and mail) | done | `crates/editor-gpui/src/link.rs`; test `only_web_and_mail_addresses_open` |
| MRK-17 | Command-click on a link to a block of this document goes to the block | partial | `EditorState::follow_block_link`; test `a_link_to_a_block_goes_to_it`; not checked on macOS |
| MRK-18 | An address typed or pasted becomes a link by itself | missing | Not built; no rule in `crates/editor-commands/src/rules.rs` |
| MRK-19 | An address pasted over selected text links that text | missing | Not built; paste replaces the selection (`crates/editor-commands/src/paste.rs`) |
| MRK-20 | Link hover card with the address and edit, copy and remove | missing | Not built; the bar opens from Command-K and the toolbar only |
| MRK-21 | Links open through `Host` rather than the platform | missing | `Host` is not defined (`docs/FEATURES.md` 100) |
| MRK-22 | Highlight in the default color, toolbar and Command-Shift-H | partial | `editor_commands::toggle_highlight`; `editor_model::DEFAULT_HIGHLIGHT`; not checked on macOS |
| MRK-23 | A named highlight is kept and drawn in the theme's light color of that name | partial | Test `highlighting_keeps_a_named_highlight` in `crates/editor-gpui/tests/color.rs` |
| MRK-24 | Choosing a highlight color (a background color for text) from the view | missing | `docs/status.md`: a color for the background of text is not built |
| MRK-25 | Text color: six theme colors and None, from the toolbar's Color row | partial | `editor_commands::set_color`; `crates/editor-gpui/src/colors.rs`; not checked on macOS |
| MRK-26 | A swatch shows as on only when all of the selection has its color | partial | `selection_value`; test `text_in_two_colors_shows_no_swatch_as_on` |
| MRK-27 | A color name the view does not know is kept and drawn as ordinary text | partial | Test `a_color_this_view_does_not_know_draws_as_text` |
| MRK-28 | Toolbar buttons show which marks the selection has | done | `crates/editor-gpui/src/toolbar.rs`; test `the_toolbar_marks_and_links` |
| MRK-29 | The toolbar is driven from the keys (Option-F10, Left, Right, Enter, Escape) | partial | `docs/FEATURES.md` 83; not checked on macOS |
| MRK-30 | Clear all formatting from a selection | missing | No command |
| MRK-31 | Marks typed as Markdown inside a line (`**bold**`, `` `code` ``) turn into marks | missing | Input rules cover block prefixes only (`crates/editor-commands/src/rules.rs`) |
| MRK-32 | Marks in Markdown: bold, italic, strike, code, link, `==` highlight, `<u>` underline; text color is dropped | done | `crates/editor-formats/src/markdown.rs`, `markdown_in.rs`; test `markdown_round_trips` |
| MRK-33 | Marks in the typed clipboard payload, text color included | partial | `docs/FEATURES.md` 75; `crates/editor-gpui/tests/clipboard.rs` |
| MRK-34 | A replacement from find and replace keeps the marks of what it replaces | partial | `editor_commands::replace_matches`; `crates/editor-blocks/tests/replace.rs` |
| MRK-35 | Mark run invariants: no empty runs, no equal neighbors, runs cover the text | done | `crates/editor-model/src/inline.rs`; `crates/editor-model/tests/model.rs` |
| MRK-36 | A limit on marks per block (10,000), enforced without a panic | done | `Limits::runs` in `crates/editor-model/src/limits.rs`; test `limits_degrade_on_load` |
| MRK-37 | Concurrent mark edits from two replicas converge | done | `crates/editor-blocks/tests/convergence.rs`; `crates/editor-store/tests/store.rs` |
| MRK-38 | Comment anchors as marks | missing | M5 |
| MRK-39 | Suggestion marks (inserted, deleted) from agents | missing | M5 |
| MRK-40 | Decoration underlines (spell-check, suggestions) | missing | Waits on the use of R2 by a decoration source |
