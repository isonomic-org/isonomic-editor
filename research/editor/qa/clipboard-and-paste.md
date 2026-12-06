# Test plan: Clipboard and paste

## Scope

Copy, cut, paste, paste as plain text, the typed payload, limits, presets, and the round trip with other apps. Features: [features/clipboard-and-paste.md](../features/clipboard-and-paste.md). Design: [strategy/clipboard-and-paste.md](../strategy/clipboard-and-paste.md). Cases for behavior not built yet (CLP-21 to CLP-29) are written so they can be turned on as each lands; they are marked "when built".

## Setup

- Fixtures: `corpus/tour.md` (every tier 1 block and mark), a document of one empty paragraph, a 10,000-block document made as in `crates/editor-blocks/examples/bench.rs`.
- Presets: Document unless a case says Compact or ReadOnly.
- Platforms: Intel Mac and Apple Silicon (the system clipboard, by hand), Linux on both backends (headless windows, and by hand under X11 and Wayland).
- Other apps for round trips, by hand: a plain text editor, a browser, a word processor, a spreadsheet, a code editor, a terminal.
- Level: `headless` is a test in `crates/editor-blocks/tests`, `view` is a headless window test in `crates/editor-gpui/tests`, `hand` is run on the test machines.

## Cases

### Copy and cut

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-CLP-01 | Select "bold" inside a bold word in a paragraph; copy | Text entry is `**bold**`; payload is a one-paragraph document with the bold run | view |
| QA-CLP-02 | Select half of a heading; copy | Text has no `#`; payload block is a paragraph (part of a block is only text) | headless |
| QA-CLP-03 | Select a whole heading by triple click; copy | Text is `# ...`; payload block is a heading with its level | view |
| QA-CLP-04 | Select from the middle of block 1 to the middle of block 3; copy | Three blocks; first and last cut to the selected text; the middle whole; types kept | headless |
| QA-CLP-05 | Select a list item and its nested child as a text selection; copy | The child is nested under the item in the payload and indented in the Markdown | headless |
| QA-CLP-06 | Select only a nested child (its parent not selected); copy | The child is top level in the fragment | headless |
| QA-CLP-07 | Escape to a block selection of two blocks; copy | Both blocks whole, with all descendants | view |
| QA-CLP-08 | Caret only; copy | Nothing written; the clipboard keeps what it had | view |
| QA-CLP-09 | Select text; cut | Clipboard as copy; text gone; caret at the cut; one undo step restores text and selection | view |
| QA-CLP-10 | Block selection; cut | Blocks removed with their children; the document still has a text block last | view |
| QA-CLP-11 | Cut everything (select all to the document; cut) | One empty paragraph remains with the caret in it | view |
| QA-CLP-12 | Copy text colored red and highlighted | Markdown drops the color and keeps `==`; payload keeps both | view |
| QA-CLP-13 | Copy a selection holding a link | Markdown `[text](url)`; payload link mark with its address | headless |
| QA-CLP-14 | Copy a divider and a table of contents in a block selection | Markdown has `---` and a tagged fenced block; payload has both blocks | headless |

### Paste from this editor (typed payload)

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-CLP-15 | Copy QA-CLP-01; caret in another paragraph mid-word; paste | Bold text inserted at the caret; caret after it; block count unchanged | view |
| QA-CLP-16 | Copy two whole blocks; paste with the caret in a non-empty paragraph | Two new blocks after the current one; IDs differ from the sources; caret at the end of the last | view |
| QA-CLP-17 | Same, caret in an empty paragraph | The empty paragraph is replaced by the pasted blocks | headless |
| QA-CLP-18 | Paste the same payload twice | Two sets of blocks; all IDs distinct | headless |
| QA-CLP-19 | Cut a block; paste it elsewhere | The pasted block has a new ID (see open question in the strategy) | headless |
| QA-CLP-20 | Paste over a text selection inside one block | Selection deleted and replaced in one undo step | headless |
| QA-CLP-21 | Paste over a selection spanning three blocks | The three join as delete would, then the paste goes in; one undo restores all | headless |
| QA-CLP-22 | Paste with a block selection active | To decide: the spec is silent. Record what happens today and fix the rule | view |
| QA-CLP-23 | Copy red text; paste | Text is red (payload read, not Markdown) | view |
| QA-CLP-24 | Put a payload that is not JSON beside good Markdown; paste | Markdown is used; no error shown | view |
| QA-CLP-25 | Payload is valid JSON with an empty root | Markdown is used | view |
| QA-CLP-26 | Payload names a block type the registry does not know | The block is pasted and kept as unknown, drawn as text | headless |
| QA-CLP-27 | Undo after any paste, then redo | Undo removes the whole paste and restores the selection; redo puts it back with the same IDs | headless |

### Paste Markdown and plain text

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-CLP-28 | Clipboard text `hello`; paste mid-paragraph | Inserted as text | headless |
| QA-CLP-29 | Clipboard `**a** and *b*`; paste | One run bold, one italic | headless |
| QA-CLP-30 | Clipboard `# T\n\n- a\n- b`; paste | A heading and two bulleted items after the current block | headless |
| QA-CLP-31 | Clipboard `- a\n  - b`; paste | `b` is a child of `a` | headless |
| QA-CLP-32 | Clipboard holds a fenced code block with a language | A code block with that `language` prop | headless |
| QA-CLP-33 | Clipboard holds an unclosed `**bold` | The stars are literal text | headless |
| QA-CLP-34 | Command-Shift-V with `# T\n**b**` | Two paragraphs with the characters as typed; no heading, no bold | view |
| QA-CLP-35 | Command-Shift-V with one line | Inserted as text at the caret | view |
| QA-CLP-36 | Plain paste of text holding the atom placeholder character | The placeholder is dropped | headless |
| QA-CLP-37 | Paste a multi-block fragment in the middle of a paragraph (when built, CLP-21) | First pasted text joins the text before the caret; last takes the text after it | headless |
| QA-CLP-38 | Paste three lines into a code block (when built, CLP-22) | Three lines inside the code block; no new block; no marks | headless |
| QA-CLP-39 | Select a word; paste `https://example.org` (when built, CLP-23) | The word is linked and its text unchanged | headless |
| QA-CLP-40 | Paste `javascript:alert(1)` over a selection (when built) | No link is made; the text is pasted as text | headless |

### Presets

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-CLP-41 | Compact; paste a heading, a divider, a bulleted item | A paragraph with the heading's text and marks, no divider, the bulleted item kept | view |
| QA-CLP-42 | Compact; paste a table of contents with a child paragraph | The child takes its place | headless |
| QA-CLP-43 | Compact; paste through the payload and through Markdown | The same result both ways | view |
| QA-CLP-44 | ReadOnly; copy | Clipboard written | view |
| QA-CLP-45 | ReadOnly; cut, paste, plain paste | Nothing changes; no undo step is made | view |
| QA-CLP-46 | A preview (saved top); paste | Nothing changes | view |

### Other apps (by hand)

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-CLP-47 | Copy the tour; paste in a plain text editor | Canonical Markdown, equal to `to_markdown` | hand |
| QA-CLP-48 | Copy in the editor, paste in a second window of the editor | Payload read: colors, IDs fresh | hand |
| QA-CLP-49 | Copy a paragraph in a browser; paste | Plain text read as Markdown; no crash on odd characters | hand |
| QA-CLP-50 | Copy cells from a spreadsheet; paste | Tab-separated text as paragraphs today; a table when HTML paste is built | hand |
| QA-CLP-51 | Copy a function from a code editor; paste into a paragraph and into a code block | Text; indentation kept inside the code block | hand |
| QA-CLP-52 | Copy an image in an image viewer; paste | Nothing today; an image block through `Host` when built | hand |
| QA-CLP-53 | Copy files in the file manager; paste | Nothing today; no path text is inserted | hand |
| QA-CLP-54 | A clipboard manager replays an old entry without metadata | Markdown path is used | hand |

## Edge cases

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-CLP-55 | Paste into a document of one empty paragraph | The paragraph is replaced; the last block is still a text block | headless |
| QA-CLP-56 | Paste blocks with the caret in the last block | Blocks go after it; normalization adds nothing if the last pasted block has text | headless |
| QA-CLP-57 | Paste a fragment ending in a divider at the end of the document | A paragraph follows the divider (normalization) | headless |
| QA-CLP-58 | Paste text of exactly the paste limit, and one byte more | The first pastes; the second changes nothing | headless |
| QA-CLP-59 | Paste one line longer than the text-per-block limit | Refused or cut at a grapheme boundary; never a panic | headless |
| QA-CLP-60 | Paste a list nested 40 deep | Depth held to 32; deeper items lifted, none lost silently without a rule (to decide: lift or drop) | headless |
| QA-CLP-61 | Paste 1,000 blocks into a document 500 short of the block limit | The first 500 go in or the paste is refused; the document stays under the limit | headless |
| QA-CLP-62 | Paste text with CRLF and lone CR line ends | Same result as with LF | headless |
| QA-CLP-63 | Paste a family emoji, a flag, a Hangul syllable, a combining sequence mid-word | The caret after the paste is on a grapheme boundary; Left steps over each as one | view |
| QA-CLP-64 | Paste text holding NUL, a byte order mark, bidi controls, a lone surrogate escaped in JSON | Kept or dropped by rule; never a panic; JSON round trip equal | headless |
| QA-CLP-65 | Paste while the selection is inside a collapsed toggle's child (set by find) | The toggle opens and the paste shows | view |
| QA-CLP-66 | Paste blocks under a parent whose child policy refuses them | The refused blocks are lifted out by normalization, not deleted | headless |
| QA-CLP-67 | Payload with two blocks sharing one ID | The second is skipped with its children | headless |
| QA-CLP-68 | Payload whose child list names a missing block | Read without it; no panic | headless |
| QA-CLP-69 | Payload 20 levels of JSON nesting inside a prop over the props limit | The block is skipped or the prop dropped; the rest pastes | headless |
| QA-CLP-70 | Empty clipboard; clipboard holding only an image | Nothing changes | view |
| QA-CLP-71 | Paste with the insert menu open | To decide; record today's behavior. The menu must not stay open over stale text | view |

## IME

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-CLP-72 | Start a Japanese composition; press paste before committing | The composition is committed or cancelled first, then the paste applies; the composing range never points into pasted text | hand |
| QA-CLP-73 | Copy while composing | The copy holds committed text only, or text with the marked range as shown; to decide and keep stable | hand |
| QA-CLP-74 | Cut a selection, then compose at the caret, then undo twice | The composition is one step and the cut one step | view |
| QA-CLP-75 | Paste text copied from an input method's candidate window (full-width forms) | Inserted as it is, no normalization of width | hand |

## Collaboration conflicts

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-CLP-76 | A and B paste the same payload at the same place, then sync | Both pastes are present; all IDs distinct; order is the store's and the same on both | headless |
| QA-CLP-77 | A pastes blocks after block X while B deletes X | The pasted blocks survive under X's old parent; both converge | headless |
| QA-CLP-78 | A pastes text into block X at offset 5 while B types at offset 2 | Both texts present; A's caret (an anchor) is after its paste | headless |
| QA-CLP-79 | A cuts a selection while B types inside it | B's typed text survives the cut; both converge | headless |
| QA-CLP-80 | A pastes, B edits one pasted block, A undoes | A's undo removes only what is still A's; B's edit is kept by the rule in B5 (to confirm with the store's behavior and write down) | headless |
| QA-CLP-81 | A remote update arrives between A's copy and A's paste and deletes the source | The paste still works: the payload is self-contained | view |
| QA-CLP-82 | Three replicas each paste 50 blocks and exchange updates in random order | Identical documents after normalization; block limit holds on each | headless |

## Performance budgets

| Measure | Budget | How it is measured |
|---|---|---|
| Paste of 100 blocks into a 10,000-block document | One transaction; one frame under 8 ms on the Intel Mac after the store work | `frames` example with a paste step; counter: rows measured equals new rows in view |
| Paste of 16 MiB of text | Refused in constant time (a length check) | Unit test asserts no parse was run |
| Paste of 5,000 blocks | Under 150 ms off the frame budget, or shown behind progress; to decide | `bench` example |
| Copy of a 10,000-block selection | Under 150 ms; Markdown and JSON each written once | `bench` example |
| Blocks re-projected after a one-line paste | 1 leaf | Counter test |

CI asserts the counters only. Timings are recorded in `docs/status.md`.

## Automation

Covered today: QA-CLP-01, 09, 15 (`crates/editor-gpui/tests/view.rs`); 12, 16, 23, 24, 34 (`crates/editor-gpui/tests/clipboard.rs`, `replace.rs`); 28 to 30 (`crates/editor-blocks/tests/formats.rs`); 36 and the limits on plain text (`crates/editor-formats/tests/plain.rs`, `crates/editor-blocks/tests/replace.rs`); 41 to 45 (`crates/editor-blocks/tests/drop.rs`, `crates/editor-gpui/tests/presets.rs`); 65 in part (`crates/editor-gpui/tests/tier_two.rs`).

To add: a headless `paste.rs` in `crates/editor-blocks/tests` for QA-CLP-02 to 06, 17 to 21, 26, 27, 55 to 69; a convergence case for 76 to 82 beside `convergence.rs`; a property test that copy then paste of any selection yields a valid document whose pasted text equals the copied text; a fuzz target for the payload reader. The hand cases go in the macOS script run at each milestone.
