# Test plan: Collaboration and sync

Features: [features/collaboration.md](../features/collaboration.md). Strategy: [strategy/collaboration.md](../strategy/collaboration.md).

## Scope

Merging between replicas: sync by version, every pair of concurrent operations, repairs after import, the view under remote change, presence, and the wire. Until the documents interface (S1) exists, "two windows" means two `EditorState` values in one test process exchanging bytes.

## Setup

- Replicas A (1), B (2), C (3): `Session` values from `crates/editor-blocks/tests/common/mod.rs`, B and C opened from A's snapshot.
- `sync(x, y)`: each exports since the other's version and the other imports. `settle`: sync every pair until no import reports a change (at most four rounds).
- A lossy test network (to build): queues per pair that can delay, drop, duplicate and reorder updates under a seeded generator.
- After every case: all replicas have equal canonical JSON, equal block order, valid inline invariants, and a second `settle` changes nothing.
- View cases: two headless windows over two states. By hand: two playground windows on one Mac, then one on each of the Intel Mac and Apple Silicon, once a transport exists.

## Cases

### Sync by version

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-COL-01 | A edits; B imports `A.export_since(B.version())` | B equals A | headless |
| QA-COL-02 | Import the same bytes twice | The second returns empty `Changes` | headless |
| QA-COL-03 | A makes updates u1, u2, u3; B imports u3, then u1, then u2 | After all three B equals A; after u3 alone B is unchanged or partly changed but valid | headless |
| QA-COL-04 | B imports u1 and u3; u2 is lost; B then asks by version | The second export carries u2 and u3; B equals A | headless |
| QA-COL-05 | `export_since` with an empty version | The whole history; a fresh store importing it equals A | headless |
| QA-COL-06 | `export_since` with bytes that are not a version | Error value | headless |
| QA-COL-07 | `export_since` with a version ahead of the exporter | Empty or minimal bytes; importing them changes nothing | headless |
| QA-COL-08 | Import bytes from a different document | To state: refused, or merged as foreign blocks. Must not corrupt; no panic | headless |
| QA-COL-09 | Import truncated or random bytes | Error value; snapshot unchanged | headless |
| QA-COL-10 | A and B edit offline for 1,000 transactions each, then sync once | Converge; time recorded | headless |
| QA-COL-11 | Three replicas sync only in a ring (A to B, B to C, C to A) | All converge after two laps | headless |

### Text against text

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-COL-12 | A inserts `X` at 0, B inserts `Y` at the end of the same block | Both present, each at its place | headless |
| QA-COL-13 | A and B both insert a five-letter word at the same offset | Both words whole, not interleaved; the same order on both | headless |
| QA-COL-14 | A deletes a range; B inserts inside it | The range goes; B's insert stays | headless |
| QA-COL-15 | A and B delete overlapping ranges | The union goes; nothing is deleted twice | headless |
| QA-COL-16 | A replaces a word; B replaces the same word | Both replacements present, in one order on both; the old word gone | headless |
| QA-COL-17 | A types a family emoji; B types next to it | No replica holds half a cluster; offsets on boundaries | headless |

### Marks

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-COL-18 | A makes 0..5 bold; B makes 3..8 italic | 0..3 bold, 3..5 both, 5..8 italic | headless |
| QA-COL-19 | A makes a word bold; B removes bold from the same word | One wins, the same on both | headless |
| QA-COL-20 | A makes a word bold; B types at its end | B's text is bold (the mark expands) on both | headless |
| QA-COL-21 | A links a word; B types at its end | B's text is not linked on both | headless |
| QA-COL-22 | A links a word to one address; B to another | One address on both | headless |
| QA-COL-23 | A colors a range red; B colors an overlapping range blue | Each part has one color; the overlap has the same one on both | headless |
| QA-COL-24 | A makes a word bold; B deletes the word | The word is gone; no empty run is left | headless |
| QA-COL-25 | A inserts an atom; B makes the range around it bold | The atom keeps its attributes and is one run | headless |

### Blocks and tree

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-COL-26 | A and B each insert a block after the same block | Both present, one order on both | headless |
| QA-COL-27 | A moves block X after Y; B moves X after Z | X is in one place, the same on both; never duplicated | headless |
| QA-COL-28 | A moves X under Y; B moves Y under X | No cycle; one move wins on both; both blocks present | headless |
| QA-COL-29 | A deletes X; B edits X's text | X is deleted on both (B's edit goes with it) | headless |
| QA-COL-30 | A deletes X; B adds a child under X | State and test: the child goes with X, or is lifted. No orphan; equal on both | headless |
| QA-COL-31 | A deletes X; B moves X | X is deleted on both | headless |
| QA-COL-32 | A indents X under W; B converts W to a type that takes no children | X is lifted out after W by the normalizer on both; X keeps its ID and text | headless |
| QA-COL-33 | A and B both delete the last text block | One paragraph is added, not two; the same ID on both after settle, or two that settle to a stated result | headless |
| QA-COL-34 | A nests to depth 32 under P; B moves P under a block at depth 2 | The depth limit degrades the same way on both (see [qa/limits-and-robustness.md](limits-and-robustness.md)); no panic | headless |
| QA-COL-35 | A and B each insert 30,000 blocks offline, then sync | The 50,000-block limit degrades alike on both; no panic | headless |

### Split, join, convert

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-COL-36 | A splits a block at 5; B types at 8 | State and test (open question in the strategy): today B's text stays in the first block. Equal on both | headless |
| QA-COL-37 | A splits at 5; B splits at 5 | Two new blocks or one, stated; no text duplicated or lost | headless |
| QA-COL-38 | A joins X into W; B types in X | State and test: today B's text is lost with X. Equal on both | headless |
| QA-COL-39 | A joins X into W; B joins W into V | All text present once, in order | headless |
| QA-COL-40 | A converts X to a heading; B converts X to a quote | One kind on both | headless |
| QA-COL-41 | A converts X to code; B makes a word in X bold | Stated: the block is code with no visible marks; the stored mark is kept or stripped alike on both | headless |
| QA-COL-42 | A ticks a to-do; B unticks it | One value on both | headless |
| QA-COL-43 | A sets a callout's icon; B sets a different prop of the same block | Both props set | headless |
| QA-COL-44 | A sets a heading's level to 2; B converts it to a paragraph | Paragraph or heading, the same on both; a stale `level` prop on a paragraph is kept and harmless | headless |

### Fuzzing

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-COL-45 | Two peers, 12 seeds, 160 random steps, sync every ninth step | Converge (exists today) | headless |
| QA-COL-46 | Three peers, 50 seeds, 500 steps, random pairwise sync | Converge | headless |
| QA-COL-47 | Three peers over the lossy network: 10% drop, 10% duplicate, random reorder, then a final sync by version | Converge | headless |
| QA-COL-48 | As QA-COL-46 with undo and redo among the steps | Converge; each undo touched only its replica's steps | headless |
| QA-COL-49 | As QA-COL-46 with table operations (M3) | Converge; no cell lost for a surviving row and column | headless |
| QA-COL-50 | Nightly: 1,000 seeds of QA-COL-47 | No failure; any failing seed is added to the fixed list | headless |

### The view under remote change

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-COL-51 | A's caret is at offset 5; B inserts three characters at 0; A imports | A's caret is at 8 and has not blinked off or jumped | view |
| QA-COL-52 | A has a selection across three blocks; B deletes the middle block | A's selection covers the two that remain | view |
| QA-COL-53 | A's caret is in a block B deletes | The caret goes to the nearest position before it; A can type | view |
| QA-COL-54 | A is scrolled to row 500; B inserts 100 blocks at the top | A's first visible row stays put | view |
| QA-COL-55 | A has the insert menu open with a query; B edits another block | The menu stays open and acts on the right block | view |
| QA-COL-56 | A has the insert menu open; B deletes that block | The menu closes; no action on a missing block | view |
| QA-COL-57 | A drags a block; B deletes the drop target; A drops | The drop is refused or lands at a valid place; no panic | view |
| QA-COL-58 | A drags a block; B deletes the dragged block | The drag ends; nothing is inserted | view |
| QA-COL-59 | A has a toggle collapsed; B adds a child inside it | The child is hidden; opening shows it | view |
| QA-COL-60 | A has a toggle collapsed; B converts it to a paragraph | Its children show on A | view |
| QA-COL-61 | A has find open with 5 matches; B adds a sixth | The count becomes 6; the selected match stays the same one | view |
| QA-COL-62 | A is in `ReadOnly`; B edits | A shows B's edits and still refuses its own | view |
| QA-COL-63 | A has the link bar open on a word; B deletes the word; A presses Enter | Nothing is linked; the bar closes; no panic | view |

### Presence (M5)

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-COL-64 | B moves its caret | A shows B's caret with B's name and color within one frame of the event | view |
| QA-COL-65 | B selects across blocks | A shows a tinted range in B's color; A's own selection paints over it | view |
| QA-COL-66 | B selects blocks | A shows a halo in B's color | view |
| QA-COL-67 | A edits before B's caret | B's caret on A moves with the text (it is an anchor) | view |
| QA-COL-68 | B's presence stops arriving | B's caret is removed after the timeout on the test clock | view |
| QA-COL-69 | Ten collaborators have carets in one block | All drawn; labels do not cover the text being typed; frame budget holds | hand |
| QA-COL-70 | Presence arrives for a block not loaded or not known | Ignored; no panic | headless |
| QA-COL-71 | Presence events are never undoable and never mark the document changed | Undo stack and version unchanged | headless |

## Edge cases

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-COL-72 | Two replicas opened with the same replica number edit and sync | Detected or documented as unsupported; must not panic. The engine must prevent it | headless |
| QA-COL-73 | An update of 5 MiB | Chunked over 1 MiB frames, reassembled, imported once (after COL-23) | headless |
| QA-COL-74 | A chunk is lost | Nothing is imported; a request by version repairs it | headless |
| QA-COL-75 | A remote update adds a block of an unknown type with unknown props | Kept; shown as a placeholder; synced onward unchanged | headless |
| QA-COL-76 | A remote update sets a known prop to a value of the wrong type | The view reads the default; the stored value is kept; no panic | headless |
| QA-COL-77 | A remote update adds 2 MiB of text to one block | Degrades per the limit on the reader; the replicas still converge at the replicated level | headless |
| QA-COL-78 | A replica returns after compaction with edits older than the cut | Offered a reload; its local edits are kept as a new change or exported for the user; nothing silently lost | hand |
| QA-COL-79 | A newer peer writes a mark kind this build does not know | Text is kept; the unknown mark is kept through sync and save | headless |

## IME

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-COL-80 | A is composing in block X; B types earlier in X | A's marked text stays intact and in place; the candidate window follows | hand |
| QA-COL-81 | A is composing in X; B deletes X | The composition is cancelled cleanly; the input method is told; no panic | view |
| QA-COL-82 | A is composing in X; B splits X before the marked text | The composition continues in whichever block holds it, or is cancelled; stated and tested | view |
| QA-COL-83 | A commits a composition while an import is applied in the same frame | Both applied; one undo step for the composition | view |

## Performance budgets

| Measure | Budget | How it is checked |
|---|---|---|
| Apply a remote update of 100 operations | Under 4 ms (B16) | Report |
| Blocks re-projected for a remote text edit | Only the blocks changed | Counter in CI |
| Full reads for a remote text-only update | 0 | Counter in CI |
| Presence event to paint | Next frame; no document work | Counter: zero blocks projected |
| Sync of 1,000 offline transactions each way | Under 250 ms, to settle after measuring | Report |
| Update size per keystroke | Under 100 bytes, to settle after measuring | Report |

## Automation

- Covered today: QA-COL-01 (`concurrent_edits_converge`), QA-COL-45 (`random_concurrent_editing_converges`), parts of 12 and 26 through them.
- To add first: the pair tables (12 to 44) as named tests, since a fuzz failure is easier to read when the pair has a name; then the lossy network and QA-COL-46 to 48.
- View cases 51 to 63 need a helper that imports into a state under a headless window.
- To decide before writing: QA-COL-08, 30, 33, 36 to 38, 41, 72, 82.
