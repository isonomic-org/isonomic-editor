# Test plan: Store and transactions

Features: [features/store-and-transactions.md](../features/store-and-transactions.md). Strategy: [strategy/store-and-transactions.md](../strategy/store-and-transactions.md).

## Scope

`Store`: applying transactions, atomicity, the normalize pass, change summaries, agreement between the snapshot and the replicated bytes, anchors, open, export and incremental reads. Undo is in [qa/undo-redo.md](undo-redo.md); merging between replicas is in [qa/collaboration.md](collaboration.md).

## Setup

- A store with the standard registry and the standard normalizer (`editor_commands::normalize`), replica 1. A second store, replica 2, opened from the first's snapshot where two are needed.
- Helper `assert_matches_bytes`: export a snapshot, open it in a fresh store, and compare documents. Run it after every case below.
- Fixtures: `corpus/tour.json`; a generated 10,000-block document from `crates/editor-blocks/examples/bench.rs`.
- Headless on Linux in CI. Timings on the Intel Mac and Apple Silicon by the report task.

## Cases

### Applying transactions

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-STO-01 | Apply one transaction with each primitive in turn: insert, remove, move, set kind, set prop, set tune, replace text, add mark, remove mark | The snapshot shows each; `assert_matches_bytes` holds after each | headless |
| QA-STO-02 | Apply a transaction of five operations where the fourth is invalid | Error value; the snapshot, the version and the undo stack are as before | headless |
| QA-STO-03 | Apply an empty transaction | No change, no undo step, empty `Changes`, the version does not move | headless |
| QA-STO-04 | Apply a transaction with a selection and no operations | To decide: stored as the selection to restore, or ignored. No undo step either way | headless |
| QA-STO-05 | Apply a transaction that removes the last text block | The normalizer adds a paragraph in the same transaction; one undo step restores the removed block and takes the added one away | headless |
| QA-STO-06 | Apply a transaction that leaves a child under a parent that refuses it | The child is lifted out after its parent, in the same step, keeping its ID and text | headless |
| QA-STO-07 | Install a normalizer that always returns one more operation | The store stops after four passes; no hang; the document is valid for the model | headless |
| QA-STO-08 | Install a normalizer that returns an invalid operation | The transaction fails as a whole; the snapshot is rebuilt from the replicated document and equals the state before | headless |
| QA-STO-09 | Apply with no normalizer set | The transaction applies; no repair | headless |
| QA-STO-10 | Apply the same valid transaction to two stores opened from the same bytes | Equal snapshots; exported snapshots open to equal documents | headless |

### Change summaries

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-STO-11 | Insert a block | `Changes` lists it as added and nothing else | headless |
| QA-STO-12 | Remove a block with two children | All three are listed as removed | headless |
| QA-STO-13 | Move a block | Listed as moved; not as removed and added | headless |
| QA-STO-14 | Replace text in one block and add a mark in another | Both are listed as changed, once each | headless |
| QA-STO-15 | A transaction whose repairs touch a third block | The third block is in the same summary | headless |
| QA-STO-16 | Insert and remove the same block in one transaction | To decide: absent from the summary, or listed in both; the view must handle whichever is chosen | headless |
| QA-STO-17 | (After STO-06) Replace bytes 3..5 of a block | The summary carries the block and the range 3..5 with the new length | headless |

### Text, marks and atoms through the store

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-STO-18 | Insert plain text at the trailing edge of a bold run with explicit plain marks | The text is plain, though the mark would expand by default | headless |
| QA-STO-19 | Insert text carrying bold next to plain text | Only the inserted text is bold | headless |
| QA-STO-20 | Insert text into a link's trailing edge with no marks given | Not linked | headless |
| QA-STO-21 | Replace a range that crosses three runs with text of one run | The read-back text has the right runs; neighbors keep theirs | headless |
| QA-STO-22 | Insert and remove text holding four-byte characters, combining marks and a family emoji | Byte offsets in the snapshot agree with the stored text; no off-by-unit error | headless |
| QA-STO-23 | Add a mark over a range given in bytes that covers multi-byte text | The mark covers exactly those characters after read-back | headless |
| QA-STO-24 | Insert an atom, export, open | The atom and its attributes survive; it is one run | headless |
| QA-STO-25 | Replace text in a code block with text that holds a placeholder character and marks | Stored without the placeholder and without marks | headless |
| QA-STO-26 | Set the kind of a block from paragraph to code and back | Text kept; marks gone after the first change and not restored by the second | headless |

### Anchors

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-STO-27 | Anchor at offset 5; insert 3 bytes at offset 2 | Resolves to 8 | headless |
| QA-STO-28 | Anchor at offset 5; insert at offset 5 | To state per affinity: an anchor made with `Side::Middle` stays before or moves after. Assert what the code does and write it in the specification | headless |
| QA-STO-29 | Anchor at offset 5; delete 3..8 | Resolves to 3 | headless |
| QA-STO-30 | Anchor at the end of a block; append text | Resolves per the same rule as QA-STO-28 | headless |
| QA-STO-31 | Anchor in a block; remove the block | Resolves to `None` | headless |
| QA-STO-32 | Anchor in a block; move the block elsewhere | Resolves to the same offset in the same block | headless |
| QA-STO-33 | Anchor in a divider (no text) | An anchor is given; it resolves to offset 0 | headless |
| QA-STO-34 | Anchor at an offset past the text, or inside a code point | `None`; no panic | headless |
| QA-STO-35 | Anchor in a block; split the block before the anchor | To decide and state: the anchor stays with the first block (the text object it was made in) at its end, or follows the text to the new block. Today the text after the split is re-inserted in a new block, so the anchor stays behind | headless |
| QA-STO-36 | Anchor; undo the insertion of the text it sits in | Resolves to a valid offset; no panic | headless |
| QA-STO-37 | Anchor after multi-byte text; resolve | The byte offset lands on a character boundary | headless |
| QA-STO-38 | Anchor; export a snapshot; open it in another store; resolve the same anchor there | Same block and offset | headless |

### Open, export and incremental reads

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-STO-39 | Export a snapshot of `corpus/tour.json`, open it | Equal documents; IDs equal; the ID source is past every ID in it | headless |
| QA-STO-40 | Open bytes that are empty, truncated, or random | Error value; no panic | headless |
| QA-STO-41 | Open bytes written by a store with a type the registry does not know | The block is kept with its type name, props and text | headless |
| QA-STO-42 | Open a 10,000-block snapshot | `full_reads` is 1 | headless |
| QA-STO-43 | After opening, undo a text edit, redo it, and import a remote text edit | `full_reads` stays 1; only the edited blocks are in each summary | headless |
| QA-STO-44 | Import a remote block move | A full read is allowed; the snapshot is right | headless |
| QA-STO-45 | Open with a replica number the library rejects | The store opens with the library's own number and still issues distinct IDs | headless |
| QA-STO-46 | Open the same bytes with two different replica numbers, edit both, merge | No ID collision; converges | headless |

## Edge cases

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-STO-47 | A transaction of 50,000 inserts into an empty document | Applies or fails whole at the limit; never half | headless |
| QA-STO-48 | A transaction that would take one block past 1 MiB of text | Error value; nothing changes | headless |
| QA-STO-49 | A transaction that nests past depth 32 | Error value; nothing changes | headless |
| QA-STO-50 | A transaction naming a block ID that does not exist | Error value; nothing changes | headless |
| QA-STO-51 | Apply to a store whose snapshot holds only unknown block types | The normalizer leaves them and adds a trailing paragraph only if the last block has no text | headless |
| QA-STO-52 | Random transactions for 10,000 steps, a fixed seed, checking `assert_matches_bytes` every 100 | Always equal | headless |
| QA-STO-53 | Drop the store while a snapshot is held by another thread | The snapshot stays readable | headless |

## IME

A composition is a run of transactions joined into one undo step with `Store::join_next`. The store-level cases are QA-UND-21 to QA-UND-24 in [qa/undo-redo.md](undo-redo.md); the input cases are in [qa/ime.md](ime.md).

## Collaboration conflicts

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-STO-54 | Replica 1 holds an anchor at offset 5; replica 2 inserts 3 bytes at offset 0; import on 1 | The anchor resolves to 8 on replica 1 | headless |
| QA-STO-55 | Replica 1 holds an anchor in a block; replica 2 removes the block; import | `None` | headless |
| QA-STO-56 | An import whose repairs are needed (an illegal child arrives) | The repair is committed under the system origin; local undo does not undo it; the other replica, after sync, has the same document | headless |
| QA-STO-57 | Import the same update twice | The second import reports no change | headless |
| QA-STO-58 | Import an update that fails to decode | Error value; the snapshot is unchanged | headless |

## Performance budgets

| Measure | Budget (B16) | How it is checked |
|---|---|---|
| Store share of a keystroke, 5,000 blocks | Under 0.01 ms measured; the frame budget is p95 under 8 ms | Report |
| Apply a remote update of 100 operations | Under 4 ms (1.1 ms measured) | Report |
| Open 10,000 blocks | Under 150 ms off the main thread (148 ms store alone) | Report |
| Open 50,000 blocks | Under 1 s (1.3 s at 49,000 blocks, over) | Report; tracked as a risk |
| Background snapshot of 10,000 blocks | Under 150 ms, never on the main thread (62 ms) | Report |
| Full reads after open for text-only undo, redo, import | 0 | Counter in CI (QA-STO-43) |
| Blocks in `Changes` for one keystroke | 1 | Counter in CI |

## Automation

- Covered today in `crates/editor-store/tests/store.rs`: QA-STO-01, 02, 05 (in part), 18, 19, 27, 39, 43, and the limits case.
- Covered in `crates/editor-blocks/tests/convergence.rs`: QA-STO-56 indirectly (repairs after import settle).
- To add: the summary cases (11 to 16), the runaway and failing normalizer (07, 08), the anchor table (28 to 38), bad bytes on open (40), and the random agreement run (52).
- To decide before writing: QA-STO-04, 16, 28, 35.
