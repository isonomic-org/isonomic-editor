# Test plan: Accessibility and languages

## Scope

Roles, names, states, announcements, keyboard-only use, focus order, screen readers, bidirectional text, scripts, grapheme clusters, spell-check, reduced motion, contrast, text size and translated strings: features A11-01 to A11-30 in [features/accessibility-and-languages.md](../features/accessibility-and-languages.md). Design: [strategy/accessibility-and-languages.md](../strategy/accessibility-and-languages.md). Most of this area is not built; the cases say what must hold when it is, and which checks can run today.

## Setup

- Fixtures: `corpus/tour.md`; a new fixture `corpus/scripts.md` to add, with one paragraph each of Arabic, Hebrew, mixed Arabic and Latin with numbers, Hindi, Thai, Japanese, Simplified Chinese, Korean, and a line of emoji sequences (family, flag, skin tone, keycap); a nested list three deep with numbered and bulleted items; to-dos ticked and unticked; a toggle with children; a code block with a language.
- Presets: Document, Compact, ReadOnly.
- Machines: Intel Mac and Apple Silicon Mac with the system screen reader, the system's reduced motion, increased contrast and larger text settings; Linux on both backends with a screen reader where the UI framework supports one.
- Tools for `hand` cases: the system's accessibility inspector to read roles and names; a contrast meter.
- `view` cases read the UI framework's accessibility tree from the test window, once rows carry roles.

## Cases

### Roles, names and states

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-A11-01 | Inspect the editor element. | A role (multi-line text field or document, per the open question) and the host's name for it. | view |
| QA-A11-02 | Inspect a paragraph row. | Paragraph or text role; name is its text. | view |
| QA-A11-03 | Inspect headings of levels 1, 2, 3 and a toggle heading. | Heading role with the level. | view |
| QA-A11-04 | Inspect the third item of a numbered list nested at level 2. | List item, position 3 of its set's size, level 2; the number read matches the number drawn. | view |
| QA-A11-05 | Inspect a bulleted item that follows a numbered run. | Position 1 of its own run (a new list). | view |
| QA-A11-06 | Inspect a ticked and an unticked to-do. | Checkbox or checkable item; checked and unchecked. | view |
| QA-A11-07 | Inspect a toggle, open and collapsed. | Expanded; collapsed. Hidden children are not in the tree. | view |
| QA-A11-08 | Inspect a code block. | Code role or a group named "Code, " and its language. | view |
| QA-A11-09 | Inspect a quote, a callout, a divider, a table of contents. | Quote; note with its icon's name; separator; navigation with its entries as links. | view |
| QA-A11-10 | Inspect a block of an unknown type. | A group named by its type name; its text if any. | view |
| QA-A11-11 | Inspect an empty paragraph with the caret. | The hint is exposed as a placeholder, not as the block's text. | view |
| QA-A11-12 | Inspect linked text. | A link with its address available. | hand |
| QA-A11-13 | Inspect the handle, each block menu row, each toolbar button, each swatch, the search fields and buttons, the language button and list. | Button, menu item, text field roles; names from the string table; pressed state on marks that are on; selected state on the chosen language and color. | hand |
| QA-A11-14 | Scroll; inspect the tree. | Only visible rows plus overscan exist; the count of row elements is bounded. | view |
| QA-A11-15 | Change a to-do, a heading level, a list order; inspect again. | State and names updated in the same frame. | view |

### Announcements

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-A11-20 | Option-Shift-Up on a block. | One announcement: moved up (with its new position, to decide). | view |
| QA-A11-21 | Command-Option-2 on a paragraph. | "Heading 2" announced. | view |
| QA-A11-22 | Command-Enter on a toggle. | Collapsed or expanded announced. | view |
| QA-A11-23 | Tick a to-do. | Checked announced. | view |
| QA-A11-24 | Type in the search field; press Enter. | "N matches", then "match 2 of N"; "no matches" for none. | view |
| QA-A11-25 | Replace all. | "Replaced N". | view |
| QA-A11-26 | Undo; redo. | Announced; to decide whether with the step's kind. | view |
| QA-A11-27 | Paste three blocks. | "Pasted 3 blocks" or nothing; to decide. Never one announcement per block. | view |
| QA-A11-28 | Type an input rule (`# `). | The new type announced once. | view |
| QA-A11-29 | A remote edit changes a block the caret is not in. | No announcement. | view |
| QA-A11-30 | Hold a key that repeats a move 20 times. | Announcements do not queue without bound; the last state is what is heard. | hand |

### Keyboard only

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-A11-35 | Unplug the pointer. Write the 2,000-word document of the M1 exit criterion with every tier 1 block, marks and links. | Possible without a pointer. | hand |
| QA-A11-36 | Open the block menu for the caret's block from the keys. | Missing today. When built: opens with the first row marked; Escape returns to the text. | view |
| QA-A11-37 | Tick a to-do from the keys. | Missing today. | view |
| QA-A11-38 | Open a code block's language list from the keys and choose. | Missing today. | view |
| QA-A11-39 | Reach a table of contents entry and activate it. | Missing today. | view |
| QA-A11-40 | Option-F10 with a selection; walk the toolbar and the color row; Escape twice. | As QA-KEY-46; the marked button is visible at every step. | view |
| QA-A11-41 | Command-F; Tab through query, replace, the buttons; Shift-Tab back; Escape. | Visual order; focus mark on each; Escape returns to the text with the match selected. | view |
| QA-A11-42 | Command-K; type; Enter. Again; Escape. | Focus in the bar; returns to the text with the selection kept both ways. | view |
| QA-A11-43 | Tab in the text at the first and last block. | Indents or does nothing; focus never leaves the editor by Tab. | view |
| QA-A11-44 | With a host control before and after the editor, move focus in and out. | A stated way out exists (to decide: Escape then Tab, or a host key). | hand |
| QA-A11-45 | Move blocks across the whole document with the move keys instead of dragging. | Every drop a drag can make is reachable with move, indent and outdent. | headless |
| QA-A11-46 | Select a divider from the keys and delete it. | Reachable (through block selection today). | view |
| QA-A11-47 | ReadOnly: read the whole document with arrows; follow a link from the keys. | Motion works; following a link from the keys is missing (Command-click only): to decide. | view |

### Screen reader

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-A11-50 | Focus the editor with the screen reader on. | Its role and name are spoken. | hand |
| QA-A11-51 | Arrow down through rows. | Before R6: each row's role and name. After R6: the line of text moved to. | hand |
| QA-A11-52 | Arrow right through text. | After R6: each character; a family emoji as one item. | hand |
| QA-A11-53 | Type a word; Backspace. | After R6: characters or words echoed per the system setting; the deleted character spoken. | hand |
| QA-A11-54 | Select with Shift-arrows. | After R6: the selected text or "selected" spoken. | hand |
| QA-A11-55 | Use the screen reader's own navigation by heading. | Jumps between heading rows that are in the tree; headings outside the viewport: record the limit. | hand |
| QA-A11-56 | Use the screen reader's "read all". | Reads visible rows in order; record what happens at the viewport's end. | hand |
| QA-A11-57 | Open each menu and bar. | Announced as a menu or toolbar with the marked item. | hand |
| QA-A11-58 | Compose Japanese text with the screen reader on. | Candidates are spoken by the input method; the editor does not double-speak. | hand |

### Bidirectional text and scripts

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-A11-60 | Open `scripts.md`. | Arabic letters join; Hebrew runs right to left; numbers inside Arabic run left to right; Hindi conjuncts form; Thai marks stack; nothing shows as missing-glyph boxes. | hand |
| QA-A11-61 | Click in the middle of an Arabic word. | Caret at a cluster boundary; drawn at the right place. | hand |
| QA-A11-62 | Press Right repeatedly through mixed Arabic and Latin. | Today: logical order (the caret jumps at direction boundaries); record it. With R4: moves visually right each press. | hand |
| QA-A11-63 | Shift-Right across a direction boundary. | The shaded area may be two separate boxes; the selected text is one logical range. | hand |
| QA-A11-64 | Home and End in a right-to-left paragraph. | Line start is the right edge, end the left. | hand |
| QA-A11-65 | Type Latin in the middle of Arabic and Arabic in the middle of Latin. | Text goes in at the logical caret; the caret is drawn where the next character will appear. | hand |
| QA-A11-66 | A paragraph that starts with Arabic; one that starts with Latin and contains Arabic. | With A11-18: the first is right aligned with mirrored marker and handle; the second is not. Today: both left. | hand |
| QA-A11-67 | Double click a word in Thai, Japanese, Chinese. | A segment by Unicode rules; never a partial cluster. | view |
| QA-A11-68 | Word key with arrows through the same. | Same segments. | headless |
| QA-A11-69 | Wrap a long Chinese paragraph and a long Thai paragraph in a narrow window. | Breaks between characters or at allowed points; no overflow. | hand |
| QA-A11-70 | Find `istanbul` in text with a dotted capital I; find a word with a combining accent typed precomposed. | Per `find_text`'s rule; matches cover whole clusters. | headless |
| QA-A11-71 | Bold half of an Arabic word. | Joining is preserved across the mark boundary or the known limit is recorded. | hand |
| QA-A11-72 | Export the scripts fixture to Markdown, JSON and HTML and back. | Byte-identical text. | headless |

### Spell-check

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-A11-75 | A test host returns two misspelled ranges for a block. | Wavy underlines on those ranges; the document bytes are unchanged. | view |
| QA-A11-76 | Edit text before a range. | The underline moves with its word (anchors). | view |
| QA-A11-77 | Edit inside a range. | The underline is dropped until the host answers again. | view |
| QA-A11-78 | The host answers late for an older revision. | The stale answer is ignored. | view |
| QA-A11-79 | Copy text with underlines; export. | No trace of the decoration. | headless |

### Motion, contrast, size, strings

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-A11-80 | Turn on the system's reduced motion. | The caret is solid; no animated scroll or transition in the chrome. | hand |
| QA-A11-81 | Measure contrast of body text, placeholder, link, each text color, each highlight behind text, selection behind text, the focus mark, in light and dark. | Each meets the stated ratio; failures are filed against tokens. | hand |
| QA-A11-82 | Turn on the system's increased contrast. | Borders and focus marks strengthen if the component library supports it; nothing disappears. | hand |
| QA-A11-83 | Set the app's base font size to 200 percent. | Text, markers, boxes, handles and menus scale; nothing overlaps or clips; hit targets grow. | hand |
| QA-A11-84 | Information by color only: a highlight, a text color, the "on" state of a toolbar button, the selected match. | Each has a second signal (name in the tree, a border, a mark) or is recorded as a gap. | hand |
| QA-A11-85 | Swap the string table for a test locale with long strings. | Every placeholder, type name, button and announcement comes from the table; nothing is clipped; no English remains. | view |
| QA-A11-86 | Search the view crate for string literals shown to people. | All are in the table (a test can list them). | headless |

## Edge cases

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-A11-90 | An empty document. | The editor element and one row with a placeholder exist in the tree. | view |
| QA-A11-91 | A row whose text is 1 MiB. | Its name is cut to the stated length; building the tree stays in budget. | view |
| QA-A11-92 | Depth 32 list. | Level 32 exposed; no overflow. | view |
| QA-A11-93 | Text of only combining marks, only joiners, a right-to-left override with no pop, a NUL. | No panic; caret stops are sane; the override does not flip the chrome. | view |
| QA-A11-94 | A row name containing control characters or markup-like text. | Passed as plain text. | view |
| QA-A11-95 | A collapsed toggle with the selection sent inside by find. | It opens, and the tree shows the new rows before the announcement. | view |
| QA-A11-96 | Compact preset in a small composer. | Role and name suit a field; Enter's submit is named in the description (to decide). | hand |
| QA-A11-97 | ReadOnly. | Exposed as read-only; no editing actions offered. | view |
| QA-A11-98 | Keycap and flag sequences followed by Backspace. | One cluster each. | headless |

## IME

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-A11-100 | Compose Japanese in a right-to-left paragraph. | Marked text is placed by layout; the candidate window is near it. | hand |
| QA-A11-101 | Compose Arabic through an input method that offers candidates, if one is installed. | Works as any composition. | hand |
| QA-A11-102 | Compose with 200 percent text size. | Candidate window clears the larger line. | hand |
| QA-A11-103 | Compose with reduced motion on. | The marked underline is static. | hand |
| QA-A11-104 | Korean syllable composition next to Latin text; double click the result. | The word selected is the Hangul run by Unicode rules. | view |

## Collaboration conflicts

| ID | Concurrent edits | Expected | Level |
|---|---|---|---|
| QA-A11-110 | A (screen reader user) has focus in block X; B converts X to a heading. | A's row role updates; to decide whether a remote change to the focused row is announced. | view |
| QA-A11-111 | A's caret is in X; B deletes X. | Focus moves to a neighbour and that row is announced once. | view |
| QA-A11-112 | A and B type Arabic and Latin at the same offset. | Both runs present in the same logical order on both replicas; display follows the bidirectional rules. | headless |
| QA-A11-113 | A inserts a right-to-left override; B types after it. | Converges; no direction leak outside the block. | headless |
| QA-A11-114 | Many remote edits per second in visible rows. | No announcements; the tree updates without stealing focus. | view |
| QA-A11-115 | A has spelling underlines in X; B edits X. | Ranges move by anchors; edited ranges drop. | view |

## Performance budgets

- The accessibility tree holds elements for visible rows plus overscan only. Counter in CI: row elements with roles per frame is at most rows drawn.
- Computing list positions and levels reuses the numbering pass; no second walk of the document per frame.
- Deriving a row's name is cached with the projection cache key (block revision), so a keystroke rebuilds one name.
- With the screen reader on, keystroke to frame stays under 8 ms p95 at 5,000 blocks (B16); measured by hand.
- Spell-check decorations: applying a host answer for one block re-projects one leaf.

## Automation

- Covered today: QA-A11-70 and 98 in part by `crates/editor-blocks/tests/editing.rs` and `crates/editor-model/tests/model.rs`; QA-A11-40 by `crates/editor-gpui/tests/keyboard.rs`; QA-A11-93 by the fuzz in `crates/editor-gpui/tests/pointer.rs`.
- To add when rows carry roles: `crates/editor-gpui/tests/roles.rs` for QA-A11-01 to 11, 14, 15, 90 to 92, 97; `announce.rs` for 20 to 29; `focus.rs` for 36 to 43.
- To add now: the `corpus/scripts.md` fixture with golden files (QA-A11-72); headless word segmentation cases (QA-A11-68); the string-literal check (QA-A11-86).
- By hand only: every screen reader, layout, contrast and size case. Record per machine with pass, fail or not run.
