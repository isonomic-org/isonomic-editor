# Features: Find and replace

Specification: B20 (find and replace), B9 (decorations), B2 rule 16. Strategy: [strategy/find-and-replace.md](../strategy/find-and-replace.md). Test plan: [qa/find-and-replace.md](../qa/find-and-replace.md). References: [references/find-and-replace.md](../references/find-and-replace.md).

| ID | Feature or interaction | Status | In our code |
|---|---|---|---|
| FND-01 | Command-F opens the search bar and gives it the keyboard | done | `open_find` in `crates/editor-gpui/src/find.rs`; `Find` in `crates/editor-gpui/src/actions.rs` |
| FND-02 | The bar opens looking for the selected text when the selection is inside one block | done | `selected_text`; test `matches_follow_edits_and_the_selection_seeds_the_search` in `crates/editor-gpui/tests/find.rs` |
| FND-03 | Search as you type, ignoring case | done | `editor_commands::find_text` in `crates/editor-commands/src/find.rs`; `find_typed` |
| FND-04 | Case folding where one character lowers to several | done | `match_at` (a character whose lower case is several characters has to match all of them) |
| FND-05 | Match ends are grapheme boundaries, so every match can be selected | done | `is_boundary` in `crates/editor-commands/src/find.rs` |
| FND-06 | Matches never overlap; the search goes on after the end of the last match | done | `find_text` (`from = range.end`) |
| FND-07 | Matches are found in rich text and in code, across mark runs | done | `find_text` reads `block.content.text()` for every block with text |
| FND-08 | Typing selects the first match at or after the selection | done | `EditorState::find`; test `the_search_bar_finds_and_steps_through_matches` |
| FND-09 | Enter and Command-G go to the next match, round to the first after the last | done | `find_next(true)`; `docs/keys.md` |
| FND-10 | Shift-Enter and Command-Shift-G go to the match before, round to the last | done | `find_next(false)` |
| FND-11 | Every match is shaded while the bar is open; the selected one is the selection | done | Background ranges per leaf from `Find::matches`; `crates/editor-gpui/src/rows.rs` |
| FND-12 | The bar says which match is selected and how many there are | done | `Find::current`, `matches().len()`; `find_bar` |
| FND-13 | The selected match is scrolled into view | done | Through the selection (`select_found`); test `the_caret_is_scrolled_into_view` covers the mechanism |
| FND-14 | A match inside a collapsed toggle opens the toggle | partial | `crates/editor-gpui/src/toggle.rs`; test `whatever_selects_hidden_text_opens_its_toggle` in `crates/editor-gpui/tests/tier_two.rs`. Not yet checked on macOS |
| FND-15 | Matches are looked for again after each edit, local or remote | done | `refind`, called from `EditorState::edited`; test `matches_follow_edits_and_the_selection_seeds_the_search` |
| FND-16 | Escape closes the bar; the last match stays selected; focus returns to the text | done | `close_find`, `end_find` |
| FND-17 | Replace field and Replace, Replace all buttons with hover, press and the pointing hand | partial | `replace_buttons`; tests `crates/editor-gpui/tests/replace.rs`. FEATURES 88 |
| FND-18 | Replace changes the selected match and selects the next; with none selected it selects the next and changes nothing | partial | `replace_found`; test `the_search_bar_replaces_one_match_then_all` |
| FND-19 | Enter in the replace field is Replace and keeps the keyboard in the field | partial | `replace_typed`, `focus_replacement`; test `enter_in_the_replace_field_replaces` |
| FND-20 | Replace all changes every match as one transaction and one undo step | partial | `editor_commands::replace_matches`, `replace_all_found`; test `replacing_every_match_is_one_undo_step` in `crates/editor-blocks/tests/replace.rs` |
| FND-21 | Replace all reports how many it replaced, not how many matches there were | partial | `replaceable_matches`; test `replace_all_counts_only_what_it_replaced` |
| FND-22 | A replacement keeps the marks of the first character it replaces; in code it stays plain | partial | `replace_matches`; tests `a_replacement_keeps_the_marks_of_what_it_replaces`, `replacing_with_nothing_deletes_and_code_stays_plain` |
| FND-23 | Stale, out-of-range, off-boundary, empty or overlapping matches are skipped, never a panic | done | `replaceable_matches`; test `stale_or_broken_matches_are_skipped_not_a_panic` |
| FND-24 | A replacement that holds the query does not loop | done | Test `a_longer_replacement_that_holds_the_query_does_not_loop` |
| FND-25 | The caret goes after the last replacement | done | `replace_matches` |
| FND-26 | ReadOnly: find works, replace does not | partial | Presets refuse every transaction (`crates/editor-gpui/src/preset.rs`); the replace controls are not hidden by a test |
| FND-27 | Search runs off the main thread | missing | Runs on it; B20 names the move as still to do |
| FND-28 | Incremental search: only blocks changed by a transaction are searched again | missing | `refind` searches the whole document after each edit |
| FND-29 | Case-sensitive search | missing | Always ignores case |
| FND-30 | Whole-word search | missing | Not built (`docs/status.md`) |
| FND-31 | Regular expressions, with groups in the replacement | missing | Not built; the headless crates may name no regex crate today (`cargo xtask deps`) |
| FND-32 | Matches that span blocks (a query with a line break) | missing | A match lies inside one block |
| FND-33 | Search within the selection only | missing | Not built |
| FND-34 | Matching the labels of inline atoms (mentions, dates) | missing | Atoms are one placeholder character; none is drawn yet |
| FND-35 | Diacritic-insensitive and width-insensitive matching | missing | Only case is folded |
| FND-36 | Replacement keeps the case pattern of what it replaces | missing | Not built |
| FND-37 | Match markers in the scrollbar | missing | Not built |
| FND-38 | Search history and keeping the query between openings | missing | To check by hand what the bar keeps today |
| FND-39 | Matches as a decoration source separate from the selection, with R2 underline styles | partial | Matches are background ranges; other styles wait on R2 |
