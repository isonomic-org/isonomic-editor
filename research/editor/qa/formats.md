# Test plan: Formats

## Scope

Canonical JSON, the replicated snapshot and updates, Markdown, HTML, plain text, and the tests B17 asks for (golden files, property tests, fuzz targets). Features: [features/formats.md](../features/formats.md). Design: [strategy/formats.md](../strategy/formats.md).

## Setup

- Fixtures: `corpus/tour.md` with `tour.json`, `tour.html`, `tour.txt`. To add under `corpus/`: one file per block type (`blocks/<type>.md`), `marks.md`, `nested.md`, `unknown.json`, `hostile/*.json`, `hostile/*.md`, `large-10000.json`.
- Golden files are regenerated with `UPDATE_GOLDEN=1 cargo test -p editor-blocks --test corpus` and every diff is read.
- Registries: the standard registry; a registry with one extra type; an empty registry (every type unknown).
- Platforms: all cases are headless and run on Linux in CI. Byte equality of outputs is also checked once on Intel Mac and Apple Silicon.
- Level: `headless` is a test in `crates/editor-blocks/tests` or `crates/editor-formats/tests`; `fuzz` is a fuzz target; `hand` is a check on the test machines.

## Cases

### Canonical JSON

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-FMT-01 | Write the tour to JSON | Equals `corpus/tour.json` byte for byte | headless |
| QA-FMT-02 | Read `tour.json`, write again | Byte-equal to the input | headless |
| QA-FMT-03 | Build the same document by two different edit histories; write both | Byte-equal | headless |
| QA-FMT-04 | Inspect key order at every level | Sorted; `format` is `isonomic.doc/1` | headless |
| QA-FMT-05 | A block with every prop at its default | To decide and pin: defaults written or left out; one way only | headless |
| QA-FMT-06 | Text with marks that touch, overlap and nest | Runs written without empty or equal-adjacent ranges; read back equal | headless |
| QA-FMT-07 | Mark offsets inside a multi-byte character | The mark is dropped; text kept | headless |
| QA-FMT-08 | A mark range past the end of the text | Dropped | headless |
| QA-FMT-09 | A mark of unknown type | Dropped today; to decide whether unknown marks are kept as unknown blocks are | headless |
| QA-FMT-10 | A link mark with no address | Dropped | headless |
| QA-FMT-11 | An inline atom with attributes | One placeholder character, one run, attributes equal after round trip | headless |
| QA-FMT-12 | A block of unknown type with props, text and children | Round trip equal; drawn as text in the view | headless |
| QA-FMT-13 | `to_json_head(doc, 20)` on a 10,000-block document | A document of the first 20 top-level blocks and their subtrees; reads with `from_json` | headless |
| QA-FMT-14 | `block_to_json` on a nested list item | The item and everything under it | headless |
| QA-FMT-15 | Tunes on a block | Written under `tunes`; round trip equal | headless |
| QA-FMT-16 | IDs: 128-bit values at the extremes (0, 1, all bits set) | Round trip equal; ID 0 handled by rule (to decide whether 0 is legal) | headless |

### JSON errors and degrading

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-FMT-17 | `{` | `FormatError::Syntax` | headless |
| QA-FMT-18 | Valid JSON, no `format` | `Unsupported("no format")` | headless |
| QA-FMT-19 | `format` is `isonomic.doc/2` | `Unsupported` | headless |
| QA-FMT-20 | No `blocks`, or `blocks` not an array | `Syntax` | headless |
| QA-FMT-21 | Input longer than the import limit | `TooLarge` before any parse | headless |
| QA-FMT-22 | Two blocks with one ID | The first wins; the second and its children are skipped | headless |
| QA-FMT-23 | A block missing `id` or `type` | To pin: `Syntax` for the whole input today (`draft_from` returns an error); decide whether one bad block should be skipped instead | headless |
| QA-FMT-24 | A child under a parent whose policy is "none" | Read, then lifted by normalization on first transaction; nothing deleted | headless |
| QA-FMT-25 | Nesting 33 deep | Blocks past depth 32 skipped or lifted; no stack overflow (the reader is iterative) | headless |
| QA-FMT-26 | JSON nested 100,000 arrays deep in a prop | Error value or skipped prop; no stack overflow | headless |
| QA-FMT-27 | 50,001 blocks | 50,000 read; the rest skipped | headless |
| QA-FMT-28 | One block with 1 MiB + 1 byte of text | Block skipped or text cut on a grapheme boundary; pin which | headless |
| QA-FMT-29 | Props over 64 KiB on one block | Block skipped or props dropped; pin which | headless |
| QA-FMT-30 | 10,001 marks on one block | Limit held | headless |
| QA-FMT-31 | Duplicate keys in an object, numbers as strings, `null` where an object is expected | Error value or default; never a panic | headless |

### Markdown out

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-FMT-32 | Each tier 1 block alone | Its one Markdown form, as in the mapping table of the spec | headless |
| QA-FMT-33 | Heading levels 1 to 3; a level outside 1 to 3 in props | `#` count clamped | headless |
| QA-FMT-34 | Numbered items, three in a row, then a paragraph, then two more | `1. 2. 3.` then `1. 2.` | headless |
| QA-FMT-35 | A to-do ticked and unticked | `- [x]` and `- [ ]` | headless |
| QA-FMT-36 | A quote with text holding new lines | Every line starts with `> ` | headless |
| QA-FMT-37 | A code block whose text holds three backticks | The fence is longer than any run inside | headless |
| QA-FMT-38 | Text that reads as syntax: `# x`, `- x`, `1. x`, `> x`, `*x*`, `[x](y)`, a backslash | Escaped so it reads back as the same text | headless |
| QA-FMT-39 | Bold over italic over a link, runs that change marks mid-word | Delimiters nest and close in reverse order; reads back equal | headless |
| QA-FMT-40 | Bold text with a leading or trailing space | Reads back with the same text and the same bold range (white space trap) | headless |
| QA-FMT-41 | Inline code holding a backtick | Written so it reads back as code; today the backtick becomes `'` (pin, then fix) | headless |
| QA-FMT-42 | A link whose address holds `)` or a space | `)` written as `%29`; reads back as a link | headless |
| QA-FMT-43 | Underline and highlight | `<u>..</u>` and `==..==` | headless |
| QA-FMT-44 | Red text; a yellow highlight | Color dropped; highlight written as `==` and read back as the default | headless |
| QA-FMT-45 | Callout, toggle, table of contents, an unknown type | A fence tagged `isonomic:` and the type, body is canonical JSON; children inside it | headless |
| QA-FMT-46 | A nested list three deep with a paragraph child | Indentation by level; reads back to the same tree | headless |

### Markdown in

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-FMT-47 | `*`, `-`, `+` bullets; `1)` and `1.` numbers | Bulleted and numbered items (pin which markers are read) | headless |
| QA-FMT-48 | `[]`, `[ ]`, `[x]`, `[X]` after a bullet | To-dos, ticked as written | headless |
| QA-FMT-49 | Tabs and mixed spaces as indent | Depth read by rule; never deeper than one level below the item above | headless |
| QA-FMT-50 | An unclosed fence | The rest is code; no panic | headless |
| QA-FMT-51 | A tagged fence whose body is not JSON | Kept as a code block with the tag as its language | headless |
| QA-FMT-52 | A tagged fence naming a known type with wrong props | Props fall back to defaults | headless |
| QA-FMT-53 | Unpaired `**`, `==`, `<u>`, `[x](` | Literal text | headless |
| QA-FMT-54 | CRLF, lone CR, no final new line, only new lines | Same document as with LF; an empty input gives one empty paragraph | headless |
| QA-FMT-55 | A pipe table, an image, a footnote, a setext heading, raw HTML | Paragraphs with the text as written (until built) | headless |
| QA-FMT-56 | `to_markdown(from_markdown(x))` for each golden `x` | Equal to `x` | headless |

### HTML and plain text

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-FMT-57 | Export the tour | Equals `corpus/tour.html` | headless |
| QA-FMT-58 | Text holding `<script>`, `&`, quotes | Escaped | headless |
| QA-FMT-59 | Links with `javascript:`, `data:`, `file:` and mixed-case `HTTPS://` | The first three written as text with no `href`; pin the mixed-case rule | headless |
| QA-FMT-60 | Consecutive bulleted items, then numbered, nested | One `ul` or `ol` per run, nested inside the parent `li` | headless |
| QA-FMT-61 | The exported HTML through a strict parser | Well formed, every tag closed | headless |
| QA-FMT-62 | Plain text of a nested list | One line per block, children indented | headless |
| QA-FMT-63 | `from_plain_text` of `# a\n**b**` | Two paragraphs with those characters | headless |
| QA-FMT-64 | HTML import of a small page (when built) | Allow-listed elements become blocks and marks; a `script` gives nothing; unknown elements give their text | headless |

### Snapshot and updates

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-FMT-65 | Export a snapshot, open it | Documents equal; undo history is not carried across (pin) | headless |
| QA-FMT-66 | Apply every primitive operation, compare the snapshot with the replicated bytes read independently | Equal | headless |
| QA-FMT-67 | `export_since(version)` after ten edits; import on a copy at that version | Copies equal | headless |
| QA-FMT-68 | Import the same update twice; import updates out of order | Idempotent; converges | headless |
| QA-FMT-69 | Open truncated bytes, random bytes, an empty slice | `StoreError`; no panic | headless |
| QA-FMT-70 | Import an update that would pass a limit | Refused or degraded by B19; the store stays valid | headless |

## Edge cases

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-FMT-71 | The empty document through every format | One empty paragraph out of every reader | headless |
| QA-FMT-72 | Text with a family emoji, flags, combining marks, right-to-left text, a zero-width joiner at a mark edge | Offsets stay on grapheme boundaries; round trip equal | headless |
| QA-FMT-73 | Text with NUL, U+FFFC (the atom placeholder) with no atom, U+2028 | Kept or dropped by one rule in every format; pin it | headless |
| QA-FMT-74 | A 10,000-block document through JSON and Markdown | Round trip equal; time recorded | headless |
| QA-FMT-75 | The same fixtures on Intel Mac, Apple Silicon and Linux | Byte-equal outputs | hand |
| QA-FMT-76 | A document written by a registry with an extra type, read by the standard registry, written again | Byte-equal: unknown kept | headless |
| QA-FMT-77 | Float props: 0.1, -0.0, 1e21, NaN in input | One written form each; NaN refused | headless |

## IME

Formats take no input from an input method. One case: QA-FMT-78, save (`to_json`, `export_snapshot`) while a composition is in progress. Expected: the saved document holds the text as the store has it, with no marker of the composing range. Level: view.

## Collaboration conflicts

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-FMT-79 | Two replicas edit, sync, and each writes canonical JSON | Byte-equal | headless |
| QA-FMT-80 | Three replicas, random operations, updates exchanged in random order, then JSON, Markdown and HTML from each | All equal after normalization | headless |
| QA-FMT-81 | A imports a Markdown file while B types; sync | Imported blocks and typed text both present; IDs of imported blocks unique | headless |
| QA-FMT-82 | Both replicas open the same old-version document (when prop versions are built) | Neither makes an edit on open; versions equal | headless |
| QA-FMT-83 | An update arrives in chunks out of order with one chunk missing (when built) | Nothing applied until complete; a timeout drops the partial | headless |

## Performance budgets

| Measure | Budget | How it is measured |
|---|---|---|
| Open a 10,000-block snapshot to first frame | Under 150 ms, off the main thread | `EditorState::load`; `frames` example; recorded in `docs/status.md` |
| Background snapshot of 10,000 blocks | Under 150 ms, never on the main thread (62 ms measured, store alone) | `bench` example |
| Canonical JSON of 10,000 blocks, out and in | To set; propose under 150 ms each | `bench` example |
| Markdown import of 10,000 blocks | Off the main thread (0.77 s was measured on it) | `bench` example |
| Reader memory | No more than twice the input plus the document | Allocation counter in a test build |
| Fuzzing | No crash or hang in 10 minutes per target in CI, longer runs nightly | Fuzz job |

## Automation

Covered today: QA-FMT-01, 02, 56, 57 for the tour (`crates/editor-blocks/tests/corpus.rs`); 03 in part, 12, 17 to 19, 21, 22, 08, 53 in part (`crates/editor-blocks/tests/formats.rs`); 45 (`tier_two.rs`); 63 and limits (`crates/editor-formats/tests/plain.rs`); 65 to 68 in part (`crates/editor-store/tests/store.rs`, `crates/editor-gpui/tests/open.rs`); 79, 80 in part (`crates/editor-blocks/tests/convergence.rs`).

To add: a corpus loop that runs QA-FMT-01, 02, 56, 57 over every fixture; a hostile corpus for 17 to 31 and 69; property tests (any generated document: JSON round trip equal, Markdown round trip valid, HTML well formed); fuzz targets for `from_json`, `from_markdown`, `from_plain_text`, `Store::import`, `Store::open`; pins for every "pin" above so a change is a visible diff.
