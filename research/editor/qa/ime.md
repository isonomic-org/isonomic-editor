# Test plan: IME and text input

## Scope

Composition, marked text, the UTF-16 boundary, candidate window placement, dead keys, the accent menu, the emoji picker, dictation and text services: features IME-01 to IME-26 in [features/ime.md](../features/ime.md). Design: [strategy/ime.md](../strategy/ime.md). This file is also the manual script B22 asks for; the `hand` cases are run at every milestone and the result is written in `docs/status.md`.

## Setup

- Machines: Intel Mac (first), Apple Silicon Mac, Linux on both backends with one input method framework each for X11 and Wayland.
- Input sources on macOS: the system Japanese input method (Hiragana, romaji typing), the system Simplified Chinese pinyin input method, the system Korean 2-set input method, a US layout for dead keys, and a French layout. On Linux: one Japanese, one pinyin and one Korean (Hangul) engine.
- Document: the playground with `corpus/tour.md`, plus a paragraph long enough to wrap to three lines, a heading, a list item, a to-do, a quote, a code block and a toggle.
- Presets: Document; Compact and ReadOnly where stated.
- For `view` cases: synthetic calls to the input handler, as `platform_text_input_composes_in_place` in `crates/editor-gpui/tests/view.rs` does.
- For every `hand` case also watch: no flicker of the marked text, no jump of the scroll position, the candidate window near the marked text, and the caret visible.

## Cases

### The contract, replayed

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-IME-01 | `replace_text_in_range(None, "x")` at a caret. | `x` inserted; no marked range. | view |
| QA-IME-02 | Same with a selection inside the block. | The selection is replaced. | view |
| QA-IME-03 | `replace_text_in_range(Some(1..2), "x")` with the caret elsewhere in the block. | UTF-16 range 1..2 is replaced; caret after `x`. | view |
| QA-IME-04 | `replace_and_mark_text_in_range(None, "に", None)`, then with `"にほ"`, then commit `"日本"`. | Marked range 1..2, then 1..3, then none; text `a日本b`. | view |
| QA-IME-05 | After QA-IME-04, undo, redo, type `x`, undo. | The whole composition goes and returns as one step; `x` is its own step. | view |
| QA-IME-06 | Mark text, then `replace_and_mark_text_in_range(None, "", None)`. | Marked text is removed; no marked range; the document equals the one before; to decide whether an undo step remains (prefer none). | view |
| QA-IME-07 | Mark text, then `unmark_text`. | Marked state cleared; the text stays as committed. | view |
| QA-IME-08 | Mark `"にほん"` with `new_selected_range` 1..2. | Our selection is the second character of the marked text; `selected_text_range` reports it in UTF-16. | view |
| QA-IME-09 | `text_for_range` with a range past the end; a range that splits a surrogate pair. | Clamped; adjusted range reported; no panic. | view |
| QA-IME-10 | `selected_text_range` with a reversed selection; with a selection across blocks; with a block selection. | Reversed flag set; the head's block part only; `None` or a caret, without panic. | view |
| QA-IME-11 | `bounds_for_range` for a range on the second wrapped line. | A box on that line with the leaf's line height. Today: one pixel wide at the range's start; with IME-12 fixed: the range's width. | view |
| QA-IME-12 | `character_index_for_point` inside the head's block; in another block; outside any text. | UTF-16 index; `None`; `None`. | view |
| QA-IME-13 | `to_utf16` and `from_utf16` over ASCII, two-byte, three-byte, four-byte (surrogate pair) text; an index inside a pair; past the end. | Round trip; inside a pair rounds to a boundary; past the end clamps. | headless |
| QA-IME-14 | Mark text at the start of a paragraph with `# ` as the marked string. | No input rule fires while marked (IME-15). After commit of `# `: the rule fires once. | view |
| QA-IME-15 | Mark `/` after a space. | No insert menu while marked. | view |
| QA-IME-16 | Any handler call under ReadOnly. | No change; no marked range. | view |

### Japanese

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-IME-20 | Type `nihongo`. | Hiragana appears in place, underlined, as it is typed. | hand |
| QA-IME-21 | Press Space. | Converts to kanji; candidate window opens directly under the marked text. | hand |
| QA-IME-22 | Press Space again and Down several times. | Candidates change in place; the document shows the highlighted one. | hand |
| QA-IME-23 | Press Enter. | Commits. The block is not split. One more Enter splits. | hand |
| QA-IME-24 | Undo once. | The whole committed word goes. | hand |
| QA-IME-25 | Type a long sentence with several clauses, Space, then Left and Right to move between clauses, Shift-Left and Shift-Right to resize one. | The active clause is shown (thicker underline with IME-14); clause moves do not move our caret out of the marked text. | hand |
| QA-IME-26 | Type, then Escape. | First Escape reverts conversion to hiragana, a second cancels per the input method; our Escape ladder (block selection) does not run while composing. | hand |
| QA-IME-27 | Type, then Backspace repeatedly until the marked text is empty, then once more. | Marked text shrinks; when empty the composition ends; the next Backspace deletes committed text. No block join in the middle. | hand |
| QA-IME-28 | Compose at the end of a line that wraps as the marked text grows. | Marked text wraps; candidate window follows to the new line. | hand |
| QA-IME-29 | Compose at the start, middle and end of a paragraph; in an empty paragraph (the hint must hide). | Correct placement; the hint is gone as soon as marked text exists. | hand |
| QA-IME-30 | Compose in a heading, list item, to-do, quote, callout, toggle, code block. | Same behaviour; in code the text is plain. | hand |
| QA-IME-31 | Select a word, then type. | The word is replaced by the marked text; one undo restores the word. | hand |
| QA-IME-32 | Turn bold on at a caret, then compose and commit. | The committed text is bold. | hand |
| QA-IME-33 | Compose inside a link; at a link's trailing edge. | Inside: linked. At the edge: not linked (link does not expand). | hand |
| QA-IME-34 | While composing, click elsewhere in the same block; in another block. | The composition is committed as it stands and the caret moves (strategy point 6). No stray marked state. | hand |
| QA-IME-35 | While composing, press Command-B; Command-Z; Command-V. | To decide (see QA-KEY-103). Never a corrupt state. | hand |
| QA-IME-36 | While composing, scroll with the wheel. | Text scrolls; candidate window follows or closes; composition survives. | hand |
| QA-IME-37 | While composing, switch window and come back. | The composition is committed or cancelled cleanly. | hand |
| QA-IME-38 | Switch to katakana with the input method's key; type full-width and half-width forms. | Stored as given. | hand |
| QA-IME-39 | Type half-width `- ` and commit at a paragraph's start. | The bulleted rule fires after commit. A full-width dash does not. | hand |
| QA-IME-40 | Reconvert: select committed kanji and invoke the input method's reconversion. | Missing (IME-22): nothing happens or the platform's fallback; no corruption. | hand |

### Chinese pinyin

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-IME-45 | Type `zhongwen`. | Latin letters shown marked (with the input method's own spacing); candidate window under them. | hand |
| QA-IME-46 | Press `1` or Space. | First candidate committed. The digit is not inserted. | hand |
| QA-IME-47 | Type `nihao`, press Enter. | Commits the raw letters `nihao`; no split. | hand |
| QA-IME-48 | Type, press `2`, `3` to pick other candidates; page candidates with the bracket or arrow keys. | The picked candidate is committed; paging keys do not reach the editor. | hand |
| QA-IME-49 | Type punctuation with the input method on (comma, period, quotes). | Full-width punctuation committed directly; quotes pair as the input method decides. | hand |
| QA-IME-50 | Type a long phrase, then use Left to edit the pinyin in the middle. | The marked text is edited in place; our caret stays inside it. | hand |
| QA-IME-51 | Press Shift to toggle to Latin mid sentence, type, toggle back. | Latin goes in directly; no marked state left over. | hand |
| QA-IME-52 | Type `/` with the input method on. | Either a full-width or half-width slash per the input method; the insert menu opens only for the half-width `/` after commit. | hand |

### Korean 2-set

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-IME-55 | Type the keys for `han`. | One syllable block forms in place from three jamo; it is marked while it can still change. | hand |
| QA-IME-56 | Continue with `geul`. | The first syllable commits when the next begins; no duplicate or lost jamo. | hand |
| QA-IME-57 | Type a syllable whose final consonant moves to the next syllable when a vowel follows. | The consonant moves; the document shows the right two syllables. | hand |
| QA-IME-58 | Backspace during a syllable. | Removes one jamo at a time. After commit, Backspace removes the whole syllable (one cluster). | hand |
| QA-IME-59 | Type a syllable, press Right. | Commits and moves, or commits and stays, per the input method; never duplicates the syllable. | hand |
| QA-IME-60 | Type a syllable, press Space, Enter. | Syllable, space; then a split. The syllable is not lost on Enter. | hand |
| QA-IME-61 | Type a syllable, click elsewhere. | The syllable stays where it was typed. | hand |
| QA-IME-62 | Type quickly for 30 seconds. | No dropped or reordered jamo; undo steps are per run, not per jamo. | hand |
| QA-IME-63 | Convert to hanja with the input method's key. | Candidate window at the syllable; the choice replaces it. | hand |

### Dead keys, accent menu, emoji, dictation

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-IME-65 | US layout: Option-E, then `e`. | An accent shown marked, then one precomposed character. One undo step. | hand |
| QA-IME-66 | Option-E, then a consonant that takes no accent. | The accent and the letter as two characters, per the platform. | hand |
| QA-IME-67 | Option-E, then Escape or a click. | No stray accent left marked. | hand |
| QA-IME-68 | French layout: circumflex dead key, then `o`. | One character. | hand |
| QA-IME-69 | Hold `e` until the accent menu shows; press `2`. | The `e` is replaced by the accented letter; no digit inserted. Dismiss with Escape: the `e` stays. | hand |
| QA-IME-70 | Open the system emoji picker at a caret; choose an emoji; choose a family emoji; choose a flag. | Inserted at the caret; one cluster each; the caret after it. | hand |
| QA-IME-71 | Open the picker with a selection. | The selection is replaced. | hand |
| QA-IME-72 | Start dictation; speak a sentence; stop. | Text streams in as marked text and commits; one undo step or one per phrase, record which. | hand |
| QA-IME-73 | Dictation corrects an earlier word after more speech. | The earlier range is replaced in place (a replace of a range that is not the selection). | hand |
| QA-IME-74 | The system's text replacement or autocorrect changes a word after Space. | The word is replaced; undo restores the typed word. | hand |
| QA-IME-75 | Linux: compose key sequence for an accented letter. | One character. | hand |

## Edge cases

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-IME-80 | Compose in a document with one empty paragraph. | Works; after cancel the document is one empty paragraph. | hand |
| QA-IME-81 | Compose at the very end of the last block and at the very start of the first. | Works; candidate window on screen. | hand |
| QA-IME-82 | Compose next to a family emoji and next to a combining sequence. | Ranges never split a cluster; UTF-16 offsets are right after 4-byte characters. | view |
| QA-IME-83 | Compose in a block near 1 MiB. | Marked text that would pass the limit is refused cleanly; the platform is told to unmark. | view |
| QA-IME-84 | Compose in a nested block at depth 32. | Works. | view |
| QA-IME-85 | Compose in a block of an unknown type (drawn as text). | Works as text. | hand |
| QA-IME-86 | Compose in a child of a toggle, then collapse the toggle with the pointer. | Composition is committed; the selection leaves the hidden block. | hand |
| QA-IME-87 | ReadOnly: switch to a Japanese input method and type. | Nothing is inserted; ideally the input method does not open (IME-23). | hand |
| QA-IME-88 | Compact with submit: compose and press Enter. | Commits only. The next Enter submits. | hand |
| QA-IME-89 | Search bar focused: compose in its field. | Goes to the field; the document is untouched; matches update on commit or on each update, record which. | hand |
| QA-IME-90 | Link bar focused: compose. | Goes to the bar. | hand |
| QA-IME-91 | Insert menu open: start composing. | The query follows committed text only; the menu does not flicker per update. | hand |
| QA-IME-92 | Right-to-left paragraph: compose Latin text in it. | Marked text is placed by the layout; record what is seen (R4 pending). | hand |
| QA-IME-93 | Window on a second display with another scale factor. | Candidate window is at the right place. | hand |

## Collaboration conflicts

| ID | Concurrent edits | Expected | Level |
|---|---|---|---|
| QA-IME-95 | A composes at offset 10; B inserts text at offset 2 of the same block; B's update arrives mid composition. | With anchors (IME-17): A's marked range moves by B's length and the next update replaces the right text. Today: record the defect (the wrong range is replaced). | view |
| QA-IME-96 | A composes; B deletes the block. | A's composition is cancelled; no panic; the platform is told to unmark. | view |
| QA-IME-97 | A composes; B deletes a range that covers the marked text. | Cancelled; the document equals B's. | view |
| QA-IME-98 | A composes; B formats the paragraph bold. | A's marked and committed text end bold or plain per the mark's merge rule; converge. | view |
| QA-IME-99 | A composes (several updates); B receives each update. | B sees the marked text as ordinary text changing; B's document equals A's after commit. | headless |
| QA-IME-100 | A commits a composition, B typed elsewhere meanwhile, A undoes. | Only A's composed text goes. | headless |
| QA-IME-101 | A and B compose in the same block at different offsets. | Both commit; text of both present; neither marked range was disturbed. | hand |

## Performance budgets

- Each composition update is one transaction that re-projects one leaf, like a keystroke (B16: p95 under 8 ms at 5,000 blocks).
- UTF-16 conversion is proportional to the block's text, never to the document. For a 1 MiB block it must stay inside the keystroke budget; if it does not, cache the conversion per block revision.
- `bounds_for_range` reads cached leaf geometry; it lays nothing out.
- No timers: a stuck composition is not timed out by the editor.

## Automation

- Covered today: QA-IME-04, 05 by `crates/editor-gpui/tests/view.rs`; QA-IME-13 by the unit test in `crates/editor-gpui/src/units.rs`.
- To add as view tests: QA-IME-01 to 03, 06 to 12, 14 to 16, 82 to 84, 95 to 98 in a new `crates/editor-gpui/tests/ime.rs`.
- Cannot be automated here: every `hand` case. Record each run as a table of case IDs with pass, fail or not run, per machine and input method.
