# Test plan: Limits, normalization and robustness

Features: [features/limits-and-robustness.md](../features/limits-and-robustness.md). Strategy: [strategy/limits-and-robustness.md](../strategy/limits-and-robustness.md).

## Scope

Every limit in B19 on each of the four ways in (load, paste, import, remote update); the normalization rules; hostile and malformed input; property tests and fuzz targets. The pass mark for every case includes: no panic, and a valid document afterwards.

## Setup

- Stores made with `Store::with_limits` and small limits (3 blocks, depth 3, 16 bytes, 4 runs) so cases are fast, plus one run of each limit at its real default.
- Generators in the test support module: a document of n blocks, a chain of depth d, a block of b bytes, a block of r runs.
- Malformed inputs kept as files under `corpus/` beside the golden files, one per case, so a crash found once is tested for ever.
- Fuzz targets run nightly on Linux; a crash becomes a corpus file and a named test.
- Platforms: all headless cases on Linux in CI. View and by-hand cases on Linux (both backends), the Intel Mac and Apple Silicon.

## Cases

### Each limit, on each way in

"Refused" means an error value and no change. "Truncated" means the content up to the limit is kept, cut on a grapheme boundary for text and in document order for blocks.

| ID | Limit | Way in | Expected | Level |
|---|---|---|---|---|
| QA-LIM-01 | Blocks 50,000 | Command (insert the 50,001st) | Refused | headless |
| QA-LIM-02 | Blocks | Load of saved bytes holding 50,005 | The first 50,000 in document order; a notice (after LIM-15) | headless |
| QA-LIM-03 | Blocks | Paste of 10 blocks into a document of 49,995 | To state: the paste is refused whole, or 5 go in. One transaction, one undo step either way | headless |
| QA-LIM-04 | Blocks | Import of JSON, Markdown or plain text over the limit | The first 50,000; the reader reports truncation | headless |
| QA-LIM-05 | Blocks | Remote update that takes the total over | The snapshot shows 50,000; the replicated document is not corrupted; the next local edit does not delete the excess for other replicas | headless |
| QA-LIM-06 | Depth 32 | Indent a block at depth 32 | The command returns `None` | headless |
| QA-LIM-07 | Depth | Move or drag a subtree of height 3 under a block at depth 30 | Refused; `can_drop` is false, so no drop line shows | headless |
| QA-LIM-08 | Depth | Load, import or paste a chain of depth 40 | To state: blocks past 32 are lifted to depth 32 in order, or left out. No text lost if lifted | headless |
| QA-LIM-09 | Depth | Remote move that makes depth 33 | As QA-LIM-05 for depth; both replicas show the same thing | headless |
| QA-LIM-10 | Text 1 MiB | Type one more character into a full block | Refused; the caret does not move | view |
| QA-LIM-11 | Text | Paste text that would take the block over | To state: refused, or the block is filled and the rest starts a new block | headless |
| QA-LIM-12 | Text | Load or import a block of 2 MiB | Truncated to at most 1 MiB on a grapheme boundary | headless |
| QA-LIM-13 | Text | Join two blocks of 600 KiB | Refused; both blocks stay | headless |
| QA-LIM-14 | Text | Replace all that would grow a block past the limit | That replacement is skipped and the count says so, or the whole command is refused; stated | headless |
| QA-LIM-15 | Text | Remote edits that take a block over | The snapshot shows the first 1 MiB; no panic | headless |
| QA-LIM-16 | Runs 10,000 | Add a mark that would make run 10,001 | Refused | headless |
| QA-LIM-17 | Runs | Load a block with 20,000 runs | Text kept whole; marks past the limit dropped | headless |
| QA-LIM-18 | Runs | Markdown import of alternating bold and plain words, 20,000 runs in one paragraph | As QA-LIM-17 | headless |
| QA-LIM-19 | Props | Set prop 257 on one block (or the byte limit, after LIM-06 is settled) | Refused | headless |
| QA-LIM-20 | Props | Load a block with 1,000 unknown props | To state: the first 256 kept, or the block kept whole as unknown. Must not drop known props in favor of unknown ones | headless |
| QA-LIM-21 | Paste 16 MiB | Paste 16 MiB plus one byte of Markdown | Refused before parsing; the document is unchanged; a notice | view |
| QA-LIM-22 | Paste | Paste a typed payload over the limit with Markdown text under it | Refused whole; the smaller flavor is not used as a fallback without saying so | view |
| QA-LIM-23 | Paste | `from_json` with input over the limit | `FormatError`; no allocation proportional to the input beyond reading it | headless |
| QA-LIM-24 | Table 10,000 x 200 | Insert row 10,001 or column 201 (M3) | Refused | headless |
| QA-LIM-25 | Table | Paste tabular text of 300 columns (M3) | Truncated to 200 columns, or refused; stated | headless |
| QA-LIM-26 | Normalization | A transaction touching 50,000 blocks | The pass checks only touched blocks and finishes; time recorded | headless |

### Normalization rules

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-LIM-27 | Remove every block | One empty paragraph exists, with a fresh ID | headless |
| QA-LIM-28 | Make the last block a divider | A paragraph is appended after it | headless |
| QA-LIM-29 | Make the last block a table of contents, an image, an unknown type with no text | A paragraph is appended in each case | headless |
| QA-LIM-30 | Make the last block an unknown type that has text | To state: counts as a text block or not. Today content of an unknown type reads as inline text, so nothing is appended | headless |
| QA-LIM-31 | The last top-level block is a toggle whose last child is a divider | Nothing is appended (the rule is about the root's last block) | headless |
| QA-LIM-32 | Put a child under a divider | The child moves to just after the divider, same ID, same text, same children | headless |
| QA-LIM-33 | Put three children under a block that refuses them | All three are lifted, in their original order | headless |
| QA-LIM-34 | An illegal child at depth 5 whose parent is itself an illegal child | Both are lifted until legal; bounded by the depth limit | headless |
| QA-LIM-35 | A child under an unknown parent type | Left alone | headless |
| QA-LIM-36 | An unknown child under a parent with a fixed child set | To state: lifted (it is not in the set) or left (it is unknown). Deterministic on every replica | headless |
| QA-LIM-37 | Run the normalizer on `corpus/tour.json` | No operations | headless |
| QA-LIM-38 | Run the normalizer twice on any repaired document | The second run returns no operations (idempotent) | headless |
| QA-LIM-39 | Run the normalizer on the same invalid document on two replicas with different ID sources | The same structure; only the appended paragraph's ID differs, and after sync the result settles to a stated form | headless |
| QA-LIM-40 | A normalizer repair after a local transaction, then undo | The transaction and its repair are undone together | headless |
| QA-LIM-41 | A repair after an import, then undo | The repair stays | headless |

### Malformed and hostile input

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-LIM-42 | `Store::open` on empty bytes, on random bytes, on a valid snapshot cut at every length (sampled) | Error value each time | headless |
| QA-LIM-43 | `from_json` on: not JSON, the wrong `format` tag, a newer version number, a missing root, a duplicate block ID, a child listed twice, a child that names its own ancestor, an ID that is not hex | `FormatError` or a repaired document, stated per case; never a cycle or a duplicate ID in the result | headless |
| QA-LIM-44 | `from_json` with mark ranges that overlap, run past the text, sit inside a code point, or are empty | Repaired to valid runs or refused; stated | headless |
| QA-LIM-45 | `from_json` with nesting of JSON arrays 10,000 deep | Error value; no stack overflow | headless |
| QA-LIM-46 | Markdown with 10,000 nested quote markers, 10,000 unclosed emphasis markers, a fence never closed, a 1 MiB line | Parsed or truncated within the limits; time linear in input | headless |
| QA-LIM-47 | Plain text of 16 MiB of newlines | At most 50,000 paragraphs; no panic | headless |
| QA-LIM-48 | Text with NUL, lone CR, CRLF, a byte order mark, bidirectional controls, 1,000 combining marks on one base | Kept or cleaned per the format's rule; offsets stay on grapheme boundaries | headless |
| QA-LIM-49 | A link with a `javascript:` or `file:` address, an address with a leading space or mixed case, a `data:` address | Kept as a link in the document; command-click does not open it | view |
| QA-LIM-50 | A link to a block ID that does not exist | Command-click does nothing; no panic | view |
| QA-LIM-51 | A typed clipboard payload that is valid JSON of the wrong shape | Falls back to the Markdown text | view |
| QA-LIM-52 | A typed payload whose blocks carry IDs already in the document | Fresh IDs are issued; no collision | headless |
| QA-LIM-53 | A selection naming a block that is gone, or an offset past the text, given to every command | `None` from each; no panic | headless |
| QA-LIM-54 | A color name of 1 MiB, or holding control characters, in a mark value | Kept or refused by the limits; drawn as ordinary text | headless |
| QA-LIM-55 | (After R5) Pasted HTML with a script, an inline event handler, an iframe, a style sheet, a form | Only text and allow-listed structure enter the document | headless |
| QA-LIM-56 | (After `Host`) An image block whose source is a local path or a private address, with a host that grants nothing | A placeholder; nothing is read or fetched | view |

### Property tests and fuzzing

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-LIM-57 | For a random document and a random valid command: apply, undo | Canonical JSON equal to before (200 seeds) | headless |
| QA-LIM-58 | For a random document: normalize, normalize again | The second returns nothing | headless |
| QA-LIM-59 | 10,000 random commands with random selections, valid and invalid | No panic; inline invariants, tree shape and limits hold after each | headless |
| QA-LIM-60 | Fuzz `from_json` with arbitrary bytes | No panic; any accepted document is valid and round-trips | headless |
| QA-LIM-61 | Fuzz the Markdown reader with arbitrary text | No panic; output within limits | headless |
| QA-LIM-62 | Fuzz `from_plain_text` | No panic | headless |
| QA-LIM-63 | Fuzz `Store::open` and `Store::import` with arbitrary bytes and with mutated valid updates | Error or a valid snapshot; no panic; no hang | headless |
| QA-LIM-64 | Fuzz the input rules and the insert menu query with arbitrary text at arbitrary carets | No panic | headless |
| QA-LIM-65 | Round trip: JSON to document to JSON, Markdown to document to Markdown to document, over the corpus and random documents | Equal where the format is lossless; stable after one trip where it is not | headless |

## Edge cases

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-LIM-66 | Limits of zero (blocks 0, depth 0) | The store still holds a valid, empty-as-possible document; no panic | headless |
| QA-LIM-67 | Open a document saved under larger limits with smaller ones, edit, save, open with the larger ones | State what is lost; a truncated load is read-only (after decision 4) so nothing is | headless |
| QA-LIM-68 | A truncation point in the middle of a family emoji or between a base and its combining mark | The cut moves back to the cluster's start | headless |
| QA-LIM-69 | Hit a limit in `ReadOnly` and in `Compact` | Same result; no notice in `ReadOnly` for edits that cannot happen | view |
| QA-LIM-70 | Hit the text limit during an input method composition | The composition is cancelled or its commit refused; the input method is left in a clean state | hand |
| QA-LIM-71 | Hit the block limit with Enter held down | Each press is refused; no beep storm; the frame budget holds | view |

## IME

QA-LIM-70 above. Composition text counts against the text limit when committed, not while marked, so a person can still convert a long reading; to confirm by hand with the system Japanese input method.

## Collaboration conflicts

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-LIM-72 | A and B each add 30,000 blocks offline; sync | Both show the same 50,000; neither writes a delete for the rest | headless |
| QA-LIM-73 | A and B each nest 20 levels under the same block, offline; sync | Both show the same tree; depth past 32 degrades alike | headless |
| QA-LIM-74 | A and B each type 600 KiB into the same block; sync | Both show the same first 1 MiB | headless |
| QA-LIM-75 | A replica with small limits and one with default limits share a document | The small one shows less and stays valid; the large one loses nothing because of the small one's edits | headless |
| QA-LIM-76 | A makes an invalid structure by merge (QA-COL-32); A and B both repair | One repair's worth of change after settle; a second settle changes nothing | headless |

## Performance budgets

| Measure | Budget | How it is checked |
|---|---|---|
| Normalization per keystroke | Checks the touched block and its children only; 0 operations on a valid document | Counter in CI |
| Refusing a 16 MiB paste | Before parsing; under 1 ms | Report |
| Parsing a 16 MiB Markdown import | Linear in input; off the main thread | Report |
| Loading a document at every limit at once | Opens; time recorded against the 50,000-block budget (under 1 s, over today) | Report |
| Fuzz targets | No crash in the nightly run; coverage recorded | Nightly job |

## Automation

- Covered today: QA-LIM-01, 06 (in part), 16 (`limits_refuse_instead_of_panicking`, `crates/editor-model/tests/model.rs`); QA-LIM-02 and 42 in part (`limits_degrade_on_load`, `crates/editor-store/tests/store.rs`); QA-LIM-07 (`crates/editor-blocks/tests/drop.rs`, refused drops); QA-LIM-27, 28, 32 through `crates/editor-blocks/tests/editing.rs` and `convergence.rs`; QA-LIM-37 and 65 for the corpus (`corpus.rs`, `formats.rs`).
- To add first: the property tests 57 to 59 (B17, an M1 exit criterion), then the limit-by-way-in table as one table-driven test.
- To add with a nightly job: the fuzz targets 60 to 64.
- To decide before writing: QA-LIM-03, 08, 11, 14, 20, 30, 36, and the remote-update rule behind 05, 09, 15, 72 to 75.
