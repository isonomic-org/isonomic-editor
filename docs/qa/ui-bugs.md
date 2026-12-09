# UI bugs found by the end-to-end suite

Each bug has a scenario in `crates/editor-gpui/src/e2e/catalogue/` that shows it, ignored in `crates/editor-gpui/tests/e2e.rs` with the bug's number, so CI stays green while it is open. `cargo test -p editor-gpui --features e2e --test e2e -- --ignored` plays them; `qa/e2e/run.sh` says which still show. When one is fixed, its test passes: remove the `#[ignore]` and mark the entry fixed.

Severity: **high** puts text in the wrong place or loses it; **medium** makes a feature work wrongly or hides part of the window; **low** is cosmetic.

The clips play the scenario in an ordinary window, an input every 300 to 500 ms, and keep going after the failed check so the result shows. They are kept with the run's results, not in this repository.

| Bug | Title | Severity | Status |
|---|---|---|---|
| UI-01 | A remote insert before the caret leaves the caret at its old offset | high | fixed |
| UI-02 | The format toolbar covers the search field | medium | fixed |
| UI-03 | A remote split before the caret sends the caret to the start of the block | medium | fixed |
| UI-04 | Blocks pasted at the start of a block land after it | medium | fixed |
| UI-05 | A composition while a remote change arrives writes over the wrong text | high | fixed |

## UI-01: A remote insert before the caret leaves the caret at its old offset

- **Status:** fixed. `EditorState::merge` keeps the selection as an anchor through an import, and the suite's two-editor exchange now goes through it. The scenario is no longer ignored.

- **Severity:** high. **Platform:** Linux aarch64, headless window and an ordinary window; the cause is in the state, so every platform.
- **Scenario:** `the_caret_holds_through_a_remote_insert`. **Clip:** `UI-01-the_caret_holds_through_a_remote_insert.mp4`.
- **Repro:** two editors on replicas of `hello world`. In the first, click before `world` (offset 6). In the second, click at the start and type `big `. Exchange changes. In the first, type `x`.
- **Expected:** the caret moves with the text to before `world` (offset 10), and `x` goes in there: `big hello xworld`. The specification holds selection ends as anchors so remote edits move them.
- **Actual:** the caret stays at byte offset 6, now inside `hello`, and the text becomes `big hexllo world`.
- **Cause (before the fix):** `EditorState::refresh` after `Store::import` only checked that the selection was still valid; it was a raw offset, not an anchor. `EditorState::merge` now keeps the selection as an anchor through an import.

## UI-02: The format toolbar covers the search field

- **Status:** fixed. The toolbar does not show while the selection is the search's current match, the selection the search made; it shows again for that text once the search closes, and for any other text selected while the search is open. The scenario now also checks that stepping to the next match keeps the search row clear and that Escape brings the toolbar back, and is no longer ignored.

- **Severity:** medium. **Platform:** Linux aarch64, headless window and an ordinary window.
- **Scenario:** `the_toolbar_leaves_the_search_field_clear`. **Clip:** `UI-02-the_toolbar_leaves_the_search_field_clear.mp4`.
- **Repro:** a document `cat`, `concat`, `dog`. Press Command-F (Control-F off macOS) and type `cat`.
- **Expected:** the search bar stays readable: the query and the match count can be seen while typing.
- **Actual:** the first match is selected, so the format toolbar opens under it, on top of the search bar's left half; the query field is hidden behind it (toolbar from 49 to 87 px, search row from 38 to 68 px). The toolbar also covers the line under the match, here the second match.

## UI-03: A remote split before the caret sends the caret to the start of the block

- **Status:** fixed. An anchor keeps its block's text and the block after it as they were when it was taken; when the text it was in has since been split off into new blocks that follow its block, `Store::resolve` finds it there. `EditorState::merge` goes through anchors, so the caret and both ends of a selection follow their text into the new block. The scenario is no longer ignored.
- **Severity:** medium. **Platform:** Linux aarch64, headless window and an ordinary window; every platform.
- **Scenario:** `a_remote_split_before_the_caret`. **Clip:** `UI-03-a_remote_split_before_the_caret.mp4`.
- **Repro:** two editors on replicas of `alpha beta`. In the first, click at the end. In the second, click after `alpha` and press Enter. Exchange changes. In the first, type `!`.
- **Expected:** the caret follows its text into the new block, so `!` goes after `beta`: `alpha` / ` beta!`.
- **Actual:** the caret's offset no longer fits the shortened first block, and the `!` goes at its start: `!alpha` / ` beta`. Not covered by the `merge` fix that closed UI-01: that fix moves the caret for text put in before it, but a split changes the block the caret's text is in, and the offset is then read against the shortened first block.

## UI-04: Blocks pasted at the start of a block land after it

- **Status:** fixed. `editor_commands::insert_fragment` puts blocks pasted with the caret at the start of a block's text before that block; the scenario is no longer ignored.

- **Severity:** medium. **Platform:** Linux aarch64, headless window and an ordinary window.
- **Scenario:** `cut_and_paste_whole_blocks`. **Clip:** `UI-04-cut_and_paste_whole_blocks.mp4`.
- **Repro:** a document `a`, `b`, `c`. Click in `a`, press Escape and Shift-Down to select `a` and `b`, and cut with Command-X. The caret is now at the start of `c`. Paste with Command-V.
- **Expected:** the blocks go in where the caret is, before `c`: `a`, `b`, `c`, as cut and paste put back what was cut.
- **Actual:** they go in after `c`: `c`, `a`, `b`.

## UI-05: A composition while a remote change arrives writes over the wrong text

- **Status:** fixed by the same change as UI-01; the scenario passes and is no longer ignored.

- **Severity:** high. **Platform:** Linux aarch64, headless window and an ordinary window; every platform with an input method.
- **Scenario:** `a_composition_while_a_remote_edit_arrives`. **Clip:** `UI-05-a_composition_while_a_remote_edit_arrives.mp4`.
- **Repro:** two editors on replicas of `hello world`. In the first, click at the end. In the second, click at the start and type `big `. In the first, start composing with an input method (marked text `k`); while it is marked, exchange changes; go on composing (`か`) and commit `火`.
- **Expected:** the composition replaces only its own marked text: `big hello world火`.
- **Actual:** the marked range is still the old offsets, so the update replaces `o` in `world` and leaves the first marked `k` behind: `big hello w火rldk`. Both replicas end with the damaged text.

## Manual-judgment items

These need a person to look; the suite saves a screenshot for each (`EDITOR_E2E_SHOTS`), but does not decide.

| Item | What to judge | Screenshot |
|---|---|---|
| M-01 | The default highlight is a light blue close to the selection's color, so highlighted text with a caret beside it reads as still selected. | `highlight_by_key-highlight.png` |
| M-02 | A code block with a language shows it twice: on the button above the block and in a smaller label inside its top corner. | `a_code_block_takes_a_language-end.png`, and the tour document |
| M-03 | The language list opens as a wrapped row of sixteen names between the button and the code, two lines at this width, rather than a list to step through. | `a_code_block_takes_a_language-language-list.png` |
| M-04 | The search bar floats over the right part of the top lines; a match there is under the bar. | `find_shades_and_steps_through_matches-find.png` |
| M-05 | Typing while whole blocks are selected does nothing; Backspace removes them first. The specification does not say which is meant. | `select_all_then_type_replaces_everything` |
| M-06 | The block menu is taller than a short window: from a block near the top it reaches the bottom edge. | `the_block_menu_duplicates-block-menu.png` |
| M-07 | Feel: caret blink, drag thresholds, the drop line's place and the auto-scroll speed while a drag is held past the bottom can only be judged by hand, ideally on each platform. | the clips of `e2e_window` |
