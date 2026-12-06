# Test plan: Keyboard and input rules

## Scope

Every binding in `docs/keys.md`, motion by character, word, line and document, platform differences, input rules, the `/` typeahead and the submit policy: features KEY-01 to KEY-40 in [features/keyboard-and-input-rules.md](../features/keyboard-and-input-rules.md). Design: [strategy/keyboard-and-input-rules.md](../strategy/keyboard-and-input-rules.md). What the editing commands do once a key reaches them is in [qa/text-editing.md](text-editing.md).

## Setup

- Fixtures: `corpus/tour.md`; a document with one long paragraph that wraps to four lines in the test window, a short line between two long ones, a nested list, a collapsed toggle and a code block.
- Presets: Document; Compact and ReadOnly where stated.
- Platforms: Intel Mac, Apple Silicon Mac (Command, Option), Linux on both backends (Control, Alt). Run the whole `hand` table once per platform with a hardware keyboard; on macOS also once with a non-US layout (German and French) to catch layout-dependent keys.
- `view` cases press keys through the UI framework's test context (`simulate_keystrokes`), as `crates/editor-gpui/tests/keyboard.rs` does.

## Cases

### Motion

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-KEY-01 | Right across `a`, a family emoji, `b`. | Three presses. | view |
| QA-KEY-02 | Right at a block's end; Left at a block's start. | Caret at 0 of the next block; at the end of the block before. In document order, into children first. | view |
| QA-KEY-03 | Left at the first block's start; Right at the last block's end. | Nothing moves. | view |
| QA-KEY-04 | Down through a long line, a short line, a long line, from column 40. | Caret at column 40, end of the short line, column 40 again. | view |
| QA-KEY-05 | Down on a block's last line; Up on its first. | Enters the next or previous block on its first or last drawn line at the aim. | view |
| QA-KEY-06 | Down across a collapsed toggle. | Steps over the hidden rows to the next row drawn. | view |
| QA-KEY-07 | Up on the document's first line; Down on its last. | To decide: stay, or go to the line's start or end as the platform's fields do. Assert today's behaviour. | view |
| QA-KEY-08 | Home and End on the second of four wrapped lines. | Start and end of that drawn line. | view |
| QA-KEY-09 | End twice at a wrap. | Second press does not move to the next line. | view |
| QA-KEY-10 | Word key Right from the start of `one two, three`. | End of `one`, end of `two`, end of `three` (end of the word after). Word key Left: start of the word before. | view |
| QA-KEY-11 | Word key Right at a block's end. | Into the next block: to decide whether it stops at offset 0 or at the end of the first word. | view |
| QA-KEY-12 | Command-Down, Command-Up (macOS); Control-End, Control-Home (elsewhere). | End of the last block; start of the first. Revealed. | view |
| QA-KEY-13 | Each of QA-KEY-01 to 12 with Shift. | The head moves the same way; the anchor stays. | view |
| QA-KEY-14 | Command-Left, Command-Right on macOS. | Missing today (KEY-08). When bound: as Home and End. | hand |
| QA-KEY-15 | Page Down, Page Up. | Missing today (KEY-09). When bound: one viewport, caret kept in view at the same aim. | hand |
| QA-KEY-16 | Control-A, Control-E, Control-F, Control-B, Control-N, Control-P, Control-K, Control-D, Control-H on macOS. | Missing today (KEY-10). When bound: as the component library's inputs. | hand |

### Editing keys

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-KEY-20 | Backspace, Delete, word key with each, at mid text. | One cluster or one word removed. | view |
| QA-KEY-21 | Option-Backspace on Linux. | Removes a word (Option does this everywhere). | view |
| QA-KEY-22 | Command-Backspace, Command-Delete (macOS); Control-Shift with them (elsewhere). | To the start or end of the drawn line; one undo step. | view |
| QA-KEY-23 | Enter; Shift-Enter. | Both split in Document. | view |
| QA-KEY-24 | Tab, Shift-Tab on a list item; with three blocks selected. | Indent and outdent; all three move together or none. | view |
| QA-KEY-25 | Command-B, I, U, E, Command-Shift-X, Command-Shift-H on a selection; again. | Mark on, then off. At a caret: pending for what is typed next. | view |
| QA-KEY-26 | Command-K with a selection; at a caret in a link; at a caret in a word. | Link bar opens for the selection; the link; the word. | view |
| QA-KEY-27 | Command-Z, Command-Shift-Z. | Undo, redo. With nothing to undo: nothing happens. | view |
| QA-KEY-28 | Control-Y on Linux. | Missing today (KEY-18). | hand |
| QA-KEY-29 | Command-C, X, V, Command-Shift-V. | Copy, cut, paste, plain paste. | view |
| QA-KEY-30 | Command-A, four times in a nested item. | Text, block, more, everything. | view |
| QA-KEY-31 | Option-Shift-Up and Down on a block with children; at the first and last sibling. | Moves with its children among siblings; at the edge nothing happens. | view |
| QA-KEY-32 | Command-Option-0 to 8, one after another on one block. | Text, headings 1 to 3, to-do, bulleted, numbered, quote, code. Same ID each time. | view |
| QA-KEY-33 | Command-Enter in a toggle, in a child of a toggle, outside any toggle. | Collapses or opens the toggle the caret is in; outside, nothing. | view |
| QA-KEY-34 | Command-F with a selection inside one block; across blocks. | Bar opens with the selected text; without it. | view |
| QA-KEY-35 | Command-G, Command-Shift-G with the bar open, focus in the text and in the bar. | Next and previous match from both. | view |

### Escape ladder and the chrome

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-KEY-40 | Open the insert menu; Escape. | Menu closes; what was typed stays; selection is still a caret. | view |
| QA-KEY-41 | Search open, text selected; Escape; Escape. | First closes the bar (the match stays selected); second lifts to blocks. | view |
| QA-KEY-42 | During a block drag; Escape. | Blocks go back; no undo step. | view |
| QA-KEY-43 | Link bar open; Escape. | Bar closes; nothing changes. | view |
| QA-KEY-44 | Insert menu open: Up, Down past both ends, Enter. | Steps around the ends; Enter chooses; the text does not move or split. | view |
| QA-KEY-45 | Block menu open: Up, Down, Enter; Enter with no row moved to. | Does the row; closes the menu. | view |
| QA-KEY-46 | Text selected; Option-F10; Left, Right past both ends; Enter on Bold; Enter on Color; Escape; Escape. | Toolbar takes the keys, wraps around, toggles bold, enters the color row, closes the row, gives the keys back. | view |
| QA-KEY-47 | Type in the search field: `b`, Command-B, arrow keys. | The field gets them; the document does not change. | view |
| QA-KEY-48 | Window loses and regains focus mid selection. | Keys act on the same selection after regain; none are handled while unfocused. | hand |

### Input rules

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-KEY-50 | In an empty paragraph type each prefix of the table in `docs/keys.md`. | The block becomes that type with the prop set (level, checked); the prefix is gone; caret at 0. `---` makes a divider and a paragraph after with the caret in it. | headless |
| QA-KEY-51 | After each, undo once. | The paragraph with the typed prefix is back, caret after it. | headless |
| QA-KEY-52 | Type `# ` in a paragraph that already has text after the caret. | Converts; the text stays. | headless |
| QA-KEY-53 | Type `# ` in the middle of a paragraph's text. | No conversion. | headless |
| QA-KEY-54 | Type `# ` in a heading, a quote, a code block. | No conversion (rules fire in a paragraph). | headless |
| QA-KEY-55 | Type `1. ` in a bulleted item; `- ` in a to-do. | Converts between list types. `- ` in a bulleted item: nothing. | headless |
| QA-KEY-56 | Type `---` then more text; `---` with text after the caret. | No divider unless the block's whole text is `---`. | headless |
| QA-KEY-57 | Type `#` then space with a selection. | No rule at a range selection; the space replaces the selection. | headless |
| QA-KEY-58 | Paste `# title` as plain text. | No rule fires on pasted text; one paragraph. | view |
| QA-KEY-59 | Type `# ` in Compact; `- ` in Compact. | Heading is not offered: stays text. List converts. | view |
| QA-KEY-60 | Type `#`, move away, come back, type space. | Converts (the rule checks text, not key history). To decide whether that is wanted. | headless |
| QA-KEY-61 | Fire a rule, then Backspace. | Today: the block unwraps to a paragraph and the prefix is lost. With KEY-31: the prefix returns. | view |
| QA-KEY-62 | Type `7. `. | Nothing today (KEY-32). | headless |
| QA-KEY-63 | Type `**bold**`. | Stays literal today (KEY-33). | headless |
| QA-KEY-64 | Type three backticks in a nested paragraph. | A code block at the same depth, if the parent's child policy allows; else nothing. | headless |

### Typeahead

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-KEY-70 | Type `/` at a block's start; after a space; after a letter. | Opens; opens; does not open. | headless |
| QA-KEY-71 | Type `/hea`. | List narrows to headings; the first is marked. | view |
| QA-KEY-72 | Type `/zzz`. | Empty list or closed menu; Enter then splits the block as usual. Assert which. | view |
| QA-KEY-73 | Choose an entry. | `/` and the query are removed; the block converts (or a divider is inserted after a block with text); one undo step. | headless |
| QA-KEY-74 | Open, then Backspace over the `/`. | Menu closes. | view |
| QA-KEY-75 | Open, move the caret out of the query with Left or a click. | Menu closes; text stays. | view |
| QA-KEY-76 | Open near the window's bottom and right edges. | The menu stays inside the window (`the_insert_menu_stays_inside_the_window`). | view |
| QA-KEY-77 | `/` in a code block. | Does not open; to confirm against `menu_trigger`. | headless |
| QA-KEY-78 | `/` in Compact; in ReadOnly. | Compact lists only `COMPACT_KINDS`; ReadOnly never opens. | view |

### Submit policy and read-only

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-KEY-80 | Compact: type, Enter. | `EditorEvent::Submitted`; document unchanged. | view |
| QA-KEY-81 | Compact: Shift-Enter. | Splits. | view |
| QA-KEY-82 | Compact: insert menu open, Enter. | Chooses the entry; no submit. | view |
| QA-KEY-83 | Compact with an empty document: Enter. | To decide: submit an empty document or ignore. | view |
| QA-KEY-84 | ReadOnly: every key of `docs/keys.md`. | Motion, selection, copy and find work; nothing else changes the bytes; undo and redo are refused. | view |

## Edge cases

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-KEY-90 | Every bound key in a document of one empty paragraph. | No panic; document valid. | view |
| QA-KEY-91 | Every bound key with a block selection. | Each either acts on the blocks or does nothing; none panics. | view |
| QA-KEY-92 | Hold Right for 500 repeats across 100 blocks. | Caret ends where 500 single presses would. | view |
| QA-KEY-93 | Word motion across a flag sequence, a combining sequence, CJK without spaces. | Never lands inside a cluster. | headless |
| QA-KEY-94 | Down from a block into a block of an unknown type. | It is entered as text. | view |
| QA-KEY-95 | Tab at depth 32. | Nothing. | headless |
| QA-KEY-96 | A rule prefix typed into a block at the 1 MiB limit. | Conversion still works (it removes text). | headless |
| QA-KEY-97 | Two keys in one frame (type-ahead under load): `#`, space, `T`. | Heading with `T`; order kept. | view |
| QA-KEY-98 | Non-US layout: the key that types `/` needs Shift (German). | The menu opens on the character, not the key code. Mark keys still fire on the letter's position the platform reports. | hand |
| QA-KEY-99 | Caps Lock on, Command-B. | Bold toggles. | hand |

## IME

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-KEY-100 | Japanese: type `#` (full width) then space during composition. | No rule fires during composition. After commit a full-width `#` is not a prefix. | hand |
| QA-KEY-101 | Japanese: commit `- ` in half-width through the input method at a paragraph's start. | The rule fires on the committed text, as one step after the composition's step. | hand |
| QA-KEY-102 | During composition press arrows, Enter, Escape, Tab, Backspace. | They go to the input method; no editor action runs. | hand |
| QA-KEY-103 | During composition press Command-B, Command-Z. | To decide: ignored until commit (preferred) or commit first. | hand |
| QA-KEY-104 | Chinese pinyin: type `/` while composing. | No menu until commit; after commit of a `/` at a valid place the menu opens. | hand |
| QA-KEY-105 | Korean: type a syllable at the start then space. | No rule; the syllable is not removed. | hand |
| QA-KEY-106 | Dead key (Option-E then E on a US layout). | One `e` with an acute accent; no shortcut fires for Option-E. | hand |

## Collaboration conflicts

| ID | Concurrent edits | Expected | Level |
|---|---|---|---|
| QA-KEY-110 | A types `# ` (rule fires); B types text at the end of the same paragraph. | Heading with B's text; the prefix is gone on both. | headless |
| QA-KEY-111 | A fires `- `; B fires `> ` on the same paragraph. | One kind on both replicas; the other's prefix removal still applied, so no stray prefix; if a stray `- ` or `> ` can remain, record it as a known limit. | headless |
| QA-KEY-112 | A has the insert menu open on `/he`; B inserts text before the `/`. | A's menu stays on the same `/` (anchor), or closes; never removes the wrong range on choose. | view |
| QA-KEY-113 | A chooses a menu entry; B deleted the block meanwhile. | `None`; menu closes. | view |
| QA-KEY-114 | A undoes a rule firing after B typed in the block. | The kind and prefix return; B's text stays. | headless |
| QA-KEY-115 | A presses Option-Shift-Up on a block; B deletes its previous sibling. | Both converge; the block is not lost or duplicated. | headless |

## Performance budgets

- A motion key re-projects no leaf unless the selection shading changes; at most two leaves when it does.
- The rule check after a typed character is constant time: it reads the text before the caret only when the caret offset is at most the longest prefix (4 bytes).
- The `/` menu filters a fixed list; no allocation per frame while it is open and unchanged.
- Keystroke to frame stays under 8 ms p95 at 5,000 blocks (B16) with the menu open. CI asserts counters; timings by hand.

## Automation

- Covered today: QA-KEY-02, 20, 23 by `crates/editor-gpui/tests/view.rs`; 08, 09 by `view.rs` and `wrap.rs`; 10, 12 by `pointer.rs`; 22 by `lines.rs`; 31, 32 by `view.rs`; 44, 71, 76 by `view.rs`; 45, 46 by `block_menu.rs` and `keyboard.rs`; 50, 70, 73 by `crates/editor-blocks/tests/editing.rs`; 59, 78, 84 by `presets.rs`; 80, 81 by `submit.rs`; 90 by the fuzz in `pointer.rs`.
- To add: a test that walks the binding table and asserts every action has a handler and every row of `docs/keys.md` has a binding; `rules.rs` for QA-KEY-51 to 57, 60, 64; view tests for 04 to 07, 40 to 43, 47, 74, 75; conflicts 110 to 115.
