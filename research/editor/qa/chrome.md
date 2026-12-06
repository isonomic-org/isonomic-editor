# Test plan: Chrome and presets

## Scope

The insert menu, block handle and block menu, format toolbar and color row, link bar, placeholders, the code language button, presets and the submit policy. Features: [features/chrome.md](../features/chrome.md). Design: [strategy/chrome.md](../strategy/chrome.md). Dragging by the handle has its own plan; here only the press that opens the menu. Cases for pieces not built are marked "when built".

## Setup

- Fixtures: `corpus/tour.md`; a document with one block of every built type; a document long enough to scroll (200 paragraphs); a document with a custom registry that knows one extra text type.
- Presets: each case names one; Document by default.
- Window sizes: wide (1200 by 800) and narrow (360 by 480) for placement cases.
- Themes: light and dark.
- Platforms: Linux headless windows on both backends (level `view`); Intel Mac and Apple Silicon by hand (level `hand`); `headless` is a test in `crates/editor-blocks/tests`.

## Cases

### Insert menu

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-CHR-01 | Type `/` in an empty paragraph | Menu opens under the caret listing the offered types; first row selected | view |
| QA-CHR-02 | Type `a /` (slash after a space) | Opens | view |
| QA-CHR-03 | Type `a/` (slash after a letter) | Does not open | headless |
| QA-CHR-04 | Type `/` in a code block | Does not open; `/` is text | headless |
| QA-CHR-05 | Type `/he` | List narrows to entries matching "he"; selection on the first | view |
| QA-CHR-06 | Type `/zzz` | To decide: an empty state row or the menu closes; pin today's behavior | view |
| QA-CHR-07 | Type `/` and 41 more characters | Menu closes at the 41st; text stays | headless |
| QA-CHR-08 | Down past the last row; Up from the first | Wraps around | view |
| QA-CHR-09 | Enter on "Heading 1" in an empty paragraph | The paragraph becomes a heading with the same ID; `/` and the query are gone; one undo step | view |
| QA-CHR-10 | Enter on "Divider" in a paragraph with text before the slash | A divider after the block and a paragraph after it holding the caret; the query removed | view |
| QA-CHR-11 | Escape | Menu closes; `/he` stays as text; caret unchanged | view |
| QA-CHR-12 | Backspace over the `/` | Menu closes | view |
| QA-CHR-13 | Move the caret left of the `/` with the arrow | Menu closes | view |
| QA-CHR-14 | Click an entry; hover an entry | Click chooses; hover shows the wash and the pointing hand | view |
| QA-CHR-15 | Click outside the menu | Menu closes; the click places the caret | view |
| QA-CHR-16 | Open at the last line of a short window | Menu stays inside the window (above the caret or shifted) | view |
| QA-CHR-17 | Scroll with the wheel while open | Menu follows its anchor or closes; never floats detached | view |
| QA-CHR-18 | Undo after choosing | Block type and the typed `/query` return in the steps the spec gives input (to pin) | view |
| QA-CHR-19 | Compact preset: `/` | Only `COMPACT_KINDS` entries | view |
| QA-CHR-20 | ReadOnly preset: `/` | Nothing typed, nothing opens | view |
| QA-CHR-21 | Groups, icons, aliases (`/h1`, `/todo`) (when built) | Sections in a fixed order; an alias finds its entry | view |
| QA-CHR-22 | `@` then a name (when built) | Picker fed by `Host`; a slow answer for an old query is dropped | view |

### Block handle and block menu

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-CHR-23 | Hover a row | Its handle shows with the open hand cursor | hand |
| QA-CHR-24 | Press and release the handle without moving | The block is selected; the menu opens at the handle | view |
| QA-CHR-25 | Turn into: each offered type, on a paragraph with marks | Type changes; ID, text and marks kept; one undo step each | view |
| QA-CHR-26 | Turn into Code on text with bold | Text kept, marks gone (plain content) | headless |
| QA-CHR-27 | Menu on a divider | No turn-into rows (the block holds no text) | view |
| QA-CHR-28 | Duplicate a list item with nested children | A copy after it with fresh IDs for every block; the copy selected | view |
| QA-CHR-29 | Move up on the first sibling; move down on the last | Nothing changes; no undo step | headless |
| QA-CHR-30 | Delete the only block | One empty paragraph remains | headless |
| QA-CHR-31 | Copy link | Clipboard is `#block-` and 32 hex digits; the document is unchanged; no undo step | view |
| QA-CHR-32 | Command-click a link to that block from elsewhere | Toggles around it open; caret at its start; a block with no text is selected | view |
| QA-CHR-33 | Command-click `#block-` with an ID not in the document | Nothing moves; left to the host | view |
| QA-CHR-34 | Up, Down, Enter in the menu; Enter with no row moved to | Rows step around the ends; Enter does the row; with none, the menu closes | view |
| QA-CHR-35 | Escape; click outside | Menu closes; the block stays selected | view |
| QA-CHR-36 | Select three blocks; press the handle of the middle one; Delete | All three deleted in one undo step | view |
| QA-CHR-37 | Press the handle of a block outside the block selection | The selection becomes that block | view |
| QA-CHR-38 | Document with a custom registry | Turn into lists that registry's text types, not the standard set | view |
| QA-CHR-39 | Compact and ReadOnly | No handle is drawn; no menu can open | view |
| QA-CHR-40 | Tunes rows (when built) | Listed for types that take them; one transaction each | view |

### Format toolbar and colors

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-CHR-41 | Select a word | Toolbar floats above the selection | view |
| QA-CHR-42 | Collapse the selection | Toolbar goes | view |
| QA-CHR-43 | Select inside a code block | No toolbar | view |
| QA-CHR-44 | Drag a selection slowly | To pin: the toolbar appears on release, not while dragging | hand |
| QA-CHR-45 | Press each mark button; press again | Mark set on the whole selection, then removed; the button shows on, then off | view |
| QA-CHR-46 | Selection half bold | Bold shows off; one press makes all bold | view |
| QA-CHR-47 | Selection across three blocks, one of them code | Marks set on the rich text; the code untouched | headless |
| QA-CHR-48 | Press Color | Row of None and six swatches opens under the buttons | view |
| QA-CHR-49 | Choose red, then None | Text red, then uncolored; one undo step each | view |
| QA-CHR-50 | Selection in two colors | No swatch shows as on | view |
| QA-CHR-51 | A color name the theme does not know | Drawn as ordinary text; the name kept in the document | view |
| QA-CHR-52 | Press Link | The link bar opens for the selection | view |
| QA-CHR-53 | Option-F10; Right three times; Enter | Focus mark moves; the fourth button is pressed; the selection is kept | view |
| QA-CHR-54 | Option-F10; move to Color; Enter; Left, Right; Enter; Escape; Escape | Keys enter the color row, choose, close the row, then return to the text | view |
| QA-CHR-55 | Option-F10 with only a caret | Nothing happens | view |
| QA-CHR-56 | Selection near the top of the window | Toolbar goes below the selection or stays inside the window | view |
| QA-CHR-57 | Light and dark themes | Every color from tokens; contrast of the on state readable | hand |

### Link bar

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-CHR-58 | Select text; Command-K; type an address; Enter | Link set on the selection; bar closes; focus back in the text | view |
| QA-CHR-59 | Caret inside a link; Command-K | Bar opens with the link's address; the whole link is the target | view |
| QA-CHR-60 | Caret in a plain word; Command-K | The word is the target | view |
| QA-CHR-61 | Clear the address; Enter | Link removed | view |
| QA-CHR-62 | Escape | Nothing changes | view |
| QA-CHR-63 | Enter `javascript:alert(1)` | To pin: stored or refused. It must never open on Command-click | view |
| QA-CHR-64 | Command-click on `https:`, `mailto:`, `ftp:`, `file:` links | The first two open through the platform; the others do not | view |
| QA-CHR-65 | Plain click on a link | Places the caret only | view |

### Placeholders and block controls

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-CHR-66 | Caret in an empty paragraph | The invitation shows, muted; it is not in the document or in any export | view |
| QA-CHR-67 | Caret in an empty heading, list item, to-do, quote, callout, toggle | The type's name shows | view |
| QA-CHR-68 | Empty block without the caret | No hint | view |
| QA-CHR-69 | Type one character; delete it | Hint goes, then returns | view |
| QA-CHR-70 | Empty code block | No hint; a line and a caret are drawn | view |
| QA-CHR-71 | Press the language button; choose Rust | `language` prop set; one undo step; the list closes; the chosen row is marked next time | view |
| QA-CHR-72 | Press the button twice; Escape with the list open | Closes both ways; nothing changes | view |
| QA-CHR-73 | ReadOnly code block | The language name shows; nothing to press | view |
| QA-CHR-74 | A language name not in the list (from a file) | Shown as written; kept | view |

### Presets and submit

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-CHR-75 | Compact: Enter | `EditorEvent::Submitted` sent; the document unchanged | view |
| QA-CHR-76 | Compact: Shift-Enter | Block splits | view |
| QA-CHR-77 | Compact: Enter with the insert menu open | The menu takes Enter; nothing submitted | view |
| QA-CHR-78 | Compact: `# ` then space; Command-Option-1 | No heading is made by the rule or the key | view |
| QA-CHR-79 | Compact: `- ` | A bulleted item (offered) | view |
| QA-CHR-80 | Compact: Enter in an empty document | To decide: submit an empty document or do nothing | view |
| QA-CHR-81 | ReadOnly: type, Backspace, Enter, Tab, paste, undo, redo, tick a to-do, drag a handle | Nothing changes; no undo step is made | view |
| QA-CHR-82 | ReadOnly: select with keys and pointer; copy; Command-click a link; find | All work | view |
| QA-CHR-83 | Switch Document to ReadOnly with a menu open | The menu closes | view |
| QA-CHR-84 | Switch presets back and forth | The document and undo history are unchanged | view |
| QA-CHR-85 | A preview (saved top) under the Document preset | Read-only all the same | view |
| QA-CHR-86 | Compact grows with its text (when built) | Height follows content up to a host limit, then scrolls | view |

## Edge cases

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-CHR-87 | Open the insert menu, then the find bar | The menu closes; the bar opens | view |
| QA-CHR-88 | Escape with the color row, the toolbar keys and a text selection all active | Closes the row, gives back the keys, then lifts to a block selection: one per press | view |
| QA-CHR-89 | Block menu open; scroll its block out of view | Menu closes or follows; no orphan | view |
| QA-CHR-90 | Window resized narrow while each popover is open | Each stays inside the window | view |
| QA-CHR-91 | Insert menu in a block at nesting depth 32 | Opens; choosing a type the parent's child policy refuses lifts the block out, by normalization | headless |
| QA-CHR-92 | Insert menu after a family emoji and a space | Opens; the trigger offset is on a grapheme boundary | headless |
| QA-CHR-93 | `/` typed by pasting | Does not open (paste is not typing) | view |
| QA-CHR-94 | Menu on an unknown block type | Drawn as text; turn into offers known text types; the unknown type is not offered | view |
| QA-CHR-95 | Handle of a block inside a collapsed toggle | Not drawn (the row is hidden) | view |
| QA-CHR-96 | Duplicate at the block limit | Refused; no partial copy | headless |
| QA-CHR-97 | Every button, row, swatch, triangle and entry | Sets a cursor; has hover and press states | hand |
| QA-CHR-98 | 10,000-block document: open and close each popover | No frame over budget; only visible rows drawn | view |

## IME

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-CHR-99 | Compose Japanese text whose first committed character is `/` (full-width slash) | To decide: only the ASCII slash triggers; pin | hand |
| QA-CHR-100 | With the insert menu open, start a composition | The query follows committed text only; Enter that commits the composition does not choose a menu row | hand |
| QA-CHR-101 | Compose in the link bar's field | The bar's field takes the composition; Enter commits first, a second Enter sets the link | hand |
| QA-CHR-102 | Compact: Enter while composing | Commits the composition; does not submit | hand |
| QA-CHR-103 | Placeholder during composition in an empty block | The hint hides as soon as marked text exists | hand |
| QA-CHR-104 | Selection made, toolbar shown, then compose over the selection | The toolbar goes; the composition replaces the selection as one undo step | hand |

## Collaboration conflicts

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-CHR-105 | A has the insert menu open in block X; B deletes X | The menu closes; A's caret moves to a valid place; no panic | view |
| QA-CHR-106 | A has the menu open; B types before the `/` in the same block | The trigger position (an anchor) follows; the query is unchanged | view |
| QA-CHR-107 | A has the block menu open on X; B turns X into a heading; A chooses Duplicate | The heading is duplicated | view |
| QA-CHR-108 | A has the block menu open on X; B deletes X; A chooses Delete | Nothing happens; the menu closes | view |
| QA-CHR-109 | A has a selection with the toolbar; B inserts text inside it; A presses Bold | The whole selection, including B's text, is bold | view |
| QA-CHR-110 | A sets a link on a range while B sets another on an overlapping range | Both replicas show the same links after sync, by the store's rule for a value mark | headless |
| QA-CHR-111 | A opens the language list; B sets the language; A chooses another | Last writer wins on the prop; both converge; A's undo restores B's value | headless |
| QA-CHR-112 | A is ReadOnly; B edits | A shows B's edits; A still cannot edit | view |
| QA-CHR-113 | A follows a link to a block B has just deleted | Nothing moves | view |

## Performance budgets

| Measure | Budget | How it is measured |
|---|---|---|
| Keystroke to frame with the insert menu open, 5,000 blocks | p95 under 8 ms | `frames` example with a menu step |
| Rows drawn with any popover open | The same count as without | Counter in a view test |
| Blocks re-projected by opening or closing a popover | 0 | Counter test |
| Filtering the insert menu | Under 1 ms for 200 entries | Unit timing recorded, not asserted |
| A `Host` picker's answer | Never blocks a frame; a stale answer is dropped | View test with a controlled executor |

## Automation

Covered today: QA-CHR-01, 05, 09, 16 (`crates/editor-gpui/tests/view.rs`); 24, 25, 28, 31, 32, 38 (`block_menu.rs`); 34 (`tier_two.rs`); 41, 42, 45, 52 (`toolbar.rs`); 48 to 51 (`color.rs`); 53, 54 (`keyboard.rs`); 58 to 64 (`link.rs`, `pointer.rs`); 66 to 70 (`empty.rs`, `view.rs`); 71 to 73 (`code_language.rs`); 75 to 77 (`submit.rs`); 19, 39, 81, 82 (`presets.rs`).

To add: headless tests for the trigger rules (QA-CHR-03, 04, 07, 92); a view test file `popovers.rs` for 15, 17, 87 to 90; preset switching (83, 84); the collaboration cases with two stores under one view (105 to 113), importing a remote update between steps. The hand cases join the macOS script run at each milestone, with a screenshot of each piece in light and dark.
