# Test plan: Undo and redo

Features: [features/undo-redo.md](../features/undo-redo.md). Strategy: [strategy/undo-redo.md](../strategy/undo-redo.md).

## Scope

Undo and redo through the store and from the view: what forms a step, what is restored, what is not undoable, and undo with other replicas present.

## Setup

- Headless: a `Session` from `crates/editor-blocks/tests/common/mod.rs` (a store, the standard normalizer, a selection).
- View: a headless window with the `Document` preset; `ReadOnly` and `Compact` where named. Both backends on Linux.
- By hand: the playground on the Intel Mac and Apple Silicon, with the system Japanese, Chinese (pinyin) and Korean (2-set) input methods installed.
- Two-replica cases: a second session opened from the first's snapshot, with a `sync` helper that exchanges `export_since` both ways.
- No real timers: the pause cases use the test clock.

## Cases

### Basic

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-UND-01 | Type `abc`, undo | Text is empty; caret where it was before typing | headless |
| QA-UND-02 | Type `abc`, undo, redo | Text is `abc`; caret after `c` | headless |
| QA-UND-03 | Undo with nothing to undo; redo with nothing to redo | `None`; nothing changes; `can_undo` and `can_redo` were false | headless |
| QA-UND-04 | Type `abc`, undo, type `x`, redo | Redo does nothing; text is `x` | headless |
| QA-UND-05 | Do ten different commands, undo ten times, redo ten times | After the undos the document equals the start, block for block and ID for ID; after the redos it equals the end | headless |
| QA-UND-06 | For every command in `editor-commands`, on `corpus/tour.json`: apply, undo | The JSON after undo equals the JSON before (property test, B17) | headless |
| QA-UND-07 | Apply, undo, redo, undo, 50 times | Stable; no growth in blocks; IDs unchanged | headless |
| QA-UND-08 | Press Command-Z and Shift-Command-Z in a window | Same as QA-UND-01 and 02; the view shows the restored selection and scrolls it into view | view |
| QA-UND-09 | Press Control-Y on Linux | Redo (after UND-26); today nothing | view |
| QA-UND-10 | Open the block menu, the insert menu, the find bar or the link bar; press Command-Z with the keyboard in the bar's field | To decide: the field's own undo, or the document's. State it per surface and test it | view |

### What forms a step

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-UND-11 | Type `hello world` without moving the caret, undo once | All of it goes (today). After UND-07 or UND-08: only what followed the last boundary | headless |
| QA-UND-12 | Type `ab`, click elsewhere and back to the same offset, type `cd`, undo | `cd` goes, `ab` stays | view |
| QA-UND-13 | Type `ab`, press Left then Right, type `cd`, undo | `cd` goes, `ab` stays | view |
| QA-UND-14 | Type `ab`, toggle bold, type `cd`, undo | To decide: `cd` goes alone (a pending mark is a boundary), or all four. Today the toggle at a caret makes no transaction, so the run continues if the selection chains | headless |
| QA-UND-15 | Type `ab`, press Enter, type `cd`, undo three times | `cd` goes; then the split; then `ab` | headless |
| QA-UND-16 | Type `# ` at the start of a paragraph, undo once, undo again | First the heading turns back into a paragraph showing `# `; then `# ` goes | headless |
| QA-UND-17 | Type `- `, then `item`, undo twice | `item` goes; then the list item becomes a paragraph with `- ` | headless |
| QA-UND-18 | Press Backspace five times, undo once | One character returns (today). After joined deletes: all five | headless |
| QA-UND-19 | Type `abc`, Backspace once, type `d`, undo three times | `d` goes; `c` returns; `abc` goes | headless |
| QA-UND-20 | Type `ab`, wait past the pause on the test clock, type `cd`, undo | After UND-07: `cd` goes alone | view |
| QA-UND-21 | Start a composition, change the marked text four times, commit, undo once | The whole committed text goes in one step | view |
| QA-UND-22 | Type `ab`, compose and commit a word, type `cd`, undo | To decide: composition and neighbors as one run or three. State it; by construction the composition itself is never split | view |
| QA-UND-23 | Start a composition and cancel it with Escape, then undo | The cancelled composition left no step; undo acts on the edit before it | view |
| QA-UND-24 | Call `join_next(true)`, then `join_next(false)`, then apply | The transaction starts its own step | headless |
| QA-UND-25 | Paste three blocks, undo | All three go; the selection before the paste returns | headless |
| QA-UND-26 | Cut a selection across three blocks, undo | The blocks and text return with their IDs | headless |
| QA-UND-27 | Drag two selected blocks by the handle to a new place, undo | Both return to their old place and depth | view |
| QA-UND-28 | Replace all (40 matches), undo | All 40 return in one step, marks intact | headless |
| QA-UND-29 | Duplicate a block with children, undo | The copies go; the originals are untouched | headless |
| QA-UND-30 | Tick a to-do, undo | Unticked | headless |
| QA-UND-31 | Choose a code block's language, undo | The language before returns | view |
| QA-UND-32 | Turn a paragraph into a heading from the block menu, undo | Paragraph again, same ID | view |
| QA-UND-33 | Set a link from the link bar, undo | The link is gone; the text is unchanged | view |
| QA-UND-34 | Set a text color then another color, undo twice | The first color returns; then none | headless |
| QA-UND-35 | Delete the only block's content so the normalizer adds a paragraph, undo | The document is exactly as before; the added paragraph is gone | headless |
| QA-UND-36 | Indent a block under a parent, convert the parent to a type that refuses children (the child is lifted), undo | One undo restores both the type and the child's place | headless |

### Selection and view after undo

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-UND-37 | Select a word, type over it, undo | The word returns and is selected again | headless |
| QA-UND-38 | Select three blocks as a block selection, delete, undo | The blocks return; the block selection returns | view |
| QA-UND-39 | Edit a block, scroll 200 rows away, undo | The view scrolls to the restored selection | view |
| QA-UND-40 | Edit inside a toggle, collapse it, undo | The toggle opens and the selection is shown | view |
| QA-UND-41 | Collapse a toggle, press undo | The toggle stays collapsed; the last edit before it is undone | view |
| QA-UND-42 | Undo while the insert menu is open | The menu closes or refilters against the new text; no stale menu acts on old offsets | view |
| QA-UND-43 | Undo while the find bar is open | Matches are searched again; the count is right | view |
| QA-UND-44 | Undo while text is selected by a drag in progress | To decide: ignored until the button is released, or applied with the selection clamped. No panic | view |

## Edge cases

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-UND-45 | In `ReadOnly`, press Command-Z after edits made before the preset was set | Nothing changes | view |
| QA-UND-46 | In a preview (`EditorState::preview`), undo | Nothing changes | view |
| QA-UND-47 | Fail a transaction (an invalid operation), then undo | The failed transaction left no step; undo acts on the one before | headless |
| QA-UND-48 | Make 100,001 single-commit steps, undo all | The oldest step is gone; no panic; the rest undo in order | headless |
| QA-UND-49 | Undo a step that inserted a block at depth 32 | The block goes; redo puts it back at depth 32 | headless |
| QA-UND-50 | Undo typing of a family emoji, a flag and a combining sequence | Whole clusters go; the text is never left with half a cluster | headless |
| QA-UND-51 | Undo a paste that was truncated by a limit | Exactly what was inserted goes | headless |
| QA-UND-52 | Undo after `set_state` swapped a preview for the loaded document | The loaded document has no steps from the preview | view |
| QA-UND-53 | Undo a conversion of an unknown block type (if conversion is offered) | Type, props and text return exactly | headless |
| QA-UND-54 | Random commands with undo and redo mixed in, 10,000 steps, a fixed seed | No panic; invariants hold; snapshot equals the replicated bytes | headless |

## IME

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-UND-55 | Japanese: type `nihongo`, convert with Space, commit with Enter, undo | The committed word goes in one step; no romaji is left | hand |
| QA-UND-56 | Chinese pinyin: type `zhongwen`, choose a candidate with a digit, undo | The chosen characters go in one step | hand |
| QA-UND-57 | Korean 2-set: type three syllables without a space, undo | State what one step is (the run of syllables, since each commit chains); no jamo are left behind | hand |
| QA-UND-58 | Dead key: Option-E then `e`, undo | The accented letter goes whole | hand |
| QA-UND-59 | Press Command-Z during a composition | The composition is cancelled or the key is given to the input method; the document's undo does not run on marked text | hand |
| QA-UND-60 | Compose over a selection, commit, undo | The selected text returns, selected | view |

## Collaboration conflicts

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-UND-61 | A types `aaa` in block 1; B types `bbb` in block 2; sync; A undoes | `aaa` goes; `bbb` stays on both after sync | headless |
| QA-UND-62 | A types `hello`; B inserts `X` inside it; sync; A undoes | A's five letters go; `X` stays; both replicas agree | headless |
| QA-UND-63 | A makes a word bold; B types inside the word; sync; A undoes | Bold is removed from A's range; B's text stays, and is not bold | headless |
| QA-UND-64 | A deletes a block; B edits its text concurrently; sync; A undoes | The block returns with B's edit in it | headless |
| QA-UND-65 | A moves a block; B deletes it; sync; A undoes | The block stays deleted (B's delete is not A's to undo); no orphan; both agree | headless |
| QA-UND-66 | A inserts a block; B adds a child under it; sync; A undoes | State the result: the block goes and the child is lifted or goes with it. Both agree and the document is valid | headless |
| QA-UND-67 | A undoes; a remote update arrives; A redoes | Redo still works and reapplies A's step over B's change | headless |
| QA-UND-68 | A imports an update that needs a repair; A undoes | The repair is not undone; A's own last step is | headless |
| QA-UND-69 | A converts a block to code; B makes text in it bold; sync; A undoes | The block is a paragraph again; whether B's bold shows is stated and equal on both | headless |
| QA-UND-70 | Three replicas each edit and undo at random, syncing in random order, a fixed seed | All three converge; each replica's undo touched only its own steps | headless |
| QA-UND-71 | (After UND-24) An agent actor inserts three blocks while the user types; the user undoes | Only the user's typing goes; "revert the agent's edit" removes the three blocks and leaves the typing | headless |

## Performance budgets

| Measure | Budget | How it is checked |
|---|---|---|
| Undo of one typing step to frame, 5,000 blocks | Inside the keystroke budget, p95 under 8 ms | Report |
| Blocks re-read by a text-only undo | Only those changed; full reads 0 | Counter in CI |
| Undo of replace-all, 1,000 matches in 10,000 blocks | Under 50 ms, to settle after measuring | Report |
| Memory per undo step | Two selections and a counter in the store; the rest is history the library keeps anyway | Report |

## Automation

- Covered today: QA-UND-01, 02 and 11 (`typing_coalesces_into_one_undo_step`, `crates/editor-store/tests/store.rs`); 05 and 15 in part (`undo_walks_back_step_by_step_and_redo_returns`, `crates/editor-blocks/tests/editing.rs`); 24 (`a_joined_change_shares_the_last_undo_step`); 25, 27, 28, 29 (`drop.rs`, `replace.rs`, `editing.rs`); 45 (`crates/editor-gpui/tests/presets.rs`); 61 (`undo_is_local_only`).
- To add first: the property test QA-UND-06, the two-replica table 62 to 69, and the view cases 39 to 43.
- To decide before writing: QA-UND-10, 14, 22, 44, 57, 66, 69.
