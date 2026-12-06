# Test plan: Document model

Features: [features/document-model.md](../features/document-model.md). Strategy: [strategy/document-model.md](../strategy/document-model.md).

## Scope

The value in `editor-model`: the block tree, IDs, content kinds, child policies, inline text and atoms, props and tunes, snapshots and revisions, the primitive operations and their errors. Not the store (see [qa/store-and-transactions.md](store-and-transactions.md)) and not limits in depth (see [qa/limits-and-robustness.md](limits-and-robustness.md)).

## Setup

- Fixtures: `corpus/tour.json` and its golden outputs; documents built in code by `crates/editor-blocks/tests/common/mod.rs`.
- Registries: the standard registry, an empty registry (every type unknown), and a registry with one extra type whose child policy is a fixed set.
- All cases are headless and run on Linux in CI; none needs a window. The by-hand cases only confirm what a person sees.
- Seeds for random cases are fixed and printed on failure.

## Cases

### Tree and order

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-MOD-01 | Insert three paragraphs at the root at indices 0, 1, 1 | Order is first, third, second; `index_in_parent` agrees for each | headless |
| QA-MOD-02 | Insert a child under a paragraph, then a grandchild | `depth` is 1, 2, 3; `parent` of each is right; `path` is `[0]`, `[0,0]`, `[0,0,0]` | headless |
| QA-MOD-03 | Call `flat` on a three-level tree | A parent comes before its children, siblings in order | headless |
| QA-MOD-04 | Walk `next_in_order` from the first block to `None`, then `prev_in_order` back | Both walks visit exactly `flat`, forward and reversed | headless |
| QA-MOD-05 | Move a block with children after a later sibling | The subtree moves whole; IDs unchanged; paths of everything under it change | headless |
| QA-MOD-06 | Move a block under its own descendant | Error value; document unchanged | headless |
| QA-MOD-07 | Move a block to where it already is | Succeeds or returns an error (to decide); in either case the document is equal and no revision other than the path's changes | headless |
| QA-MOD-08 | Remove a block with children | The block and its subtree are gone; `contains` is false for each; siblings close up | headless |
| QA-MOD-09 | Remove the only block | The model allows an empty root; the store's normalizer then adds a paragraph | headless |
| QA-MOD-10 | Insert at an index past the end | Error value; document unchanged | headless |
| QA-MOD-11 | Insert a block whose ID is already in the document | Error value; document unchanged | headless |
| QA-MOD-12 | Compare the paths of two blocks in different subtrees | Path order equals their order in `flat` | headless |

### IDs

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-MOD-13 | Take 1,000 IDs from `SeqIds` for replica 7 | All differ; each has 7 in the high half; the low half counts up from 1 | headless |
| QA-MOD-14 | `observe` an ID of replica 7 with a low half of 500, then take one | The next ID has a low half of 501 | headless |
| QA-MOD-15 | `observe` an ID of another replica | The counter does not move | headless |
| QA-MOD-16 | `observe` an ID whose low half is `u64::MAX` | No panic; the counter saturates | headless |
| QA-MOD-17 | Format and parse an ID | 32 lower-case hex digits; parsing gives the same ID | headless |
| QA-MOD-18 | Parse an empty string, 33 digits, a non-hex character, a leading `+` | Error for each; no panic | headless |
| QA-MOD-19 | Parse fewer than 32 digits | Accepted as the same number (short form) | headless |
| QA-MOD-20 | Split, join, convert, indent and move a block | The block's ID is unchanged by convert, indent and move; a split gives the new half a fresh ID; a join keeps the first block's ID | headless |
| QA-MOD-21 | Duplicate a block; paste a copied fragment | Every inserted block has a fresh ID; none equals a source ID | headless |
| QA-MOD-22 | Remove a block, then insert new blocks | No new block takes the removed ID | headless |

### Content kinds and child policy

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-MOD-23 | Insert a paragraph, a code block and a divider | Content is inline, plain and none | headless |
| QA-MOD-24 | Replace text in a divider | Error value | headless |
| QA-MOD-25 | Add a mark to a code block's text | Error value, or the mark is dropped (as the store does for plain text); never a marked run in plain content | headless |
| QA-MOD-26 | Set the kind of a paragraph with marks to code | Text kept, marks and atoms dropped | headless |
| QA-MOD-27 | Set the kind of a code block to paragraph | Text kept as one plain run | headless |
| QA-MOD-28 | Set the kind of a paragraph to divider | To decide: refused, or text dropped. Today conversion commands offer only types that hold text | headless |
| QA-MOD-29 | Ask `allows_child` for a parent with policy none, any, and a fixed set | False for all; true for all known types; true only for the named types | headless |
| QA-MOD-30 | Insert a child the parent's policy refuses, at the model level | The model accepts it (policy is the normalizer's job) or refuses (to decide and state); the normalizer lifts it out either way | headless |

### Inline text

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-MOD-31 | Build runs with an empty run in the middle | `from_runs` returns an error or drops it; the result has no empty run | headless |
| QA-MOD-32 | Build two neighboring runs with equal marks | They are one run in the result | headless |
| QA-MOD-33 | Build runs that cover less than, or more than, the text | Error value | headless |
| QA-MOD-34 | Replace the middle of a bold run with plain text | Three runs: bold, plain, bold | headless |
| QA-MOD-35 | Replace across two runs with an empty string | Runs meet; if now equal they merge | headless |
| QA-MOD-36 | Slice a text at run boundaries and inside a run | Slices concatenate back to the original | headless |
| QA-MOD-37 | Replace at a byte offset inside a multi-byte character | Error value; no panic | headless |
| QA-MOD-38 | Ask for the grapheme boundary after the first cluster of a family emoji, a flag, `e` with a combining accent, a Hangul syllable built from jamo | One step covers the whole cluster in each case | headless |
| QA-MOD-39 | Ask for word boundaries in `one two`, `one-two`, `don't`, a CJK sentence, and text with a trailing space | Boundaries match the Unicode word rules; no boundary inside a cluster | headless |
| QA-MOD-40 | Insert text at the trailing edge of a bold run and of a link run | Bold extends; link does not | headless |
| QA-MOD-41 | Add a mark over a range that half-covers an existing run of the same mark | One continuous run of that mark | headless |
| QA-MOD-42 | Remove a mark from the middle of its run | Two runs remain on either side | headless |
| QA-MOD-43 | Add a link over a range that already has a different link | The new address wins over the range; neighbors keep theirs | headless |

### Atoms

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-MOD-44 | Insert an atom in the middle of a run | The text grows by one placeholder character; the atom is one run of its own | headless |
| QA-MOD-45 | Insert two atoms side by side with equal attributes | Two runs, not merged | headless |
| QA-MOD-46 | Delete the placeholder character | The atom and its attributes are gone | headless |
| QA-MOD-47 | Put a placeholder character into plain content | Stripped (the store filters it) | headless |
| QA-MOD-48 | Type a literal placeholder character with no atom attributes into rich text | To decide: stripped on input, or kept as text that draws as nothing. Must never be read back as an atom | headless |
| QA-MOD-49 | Add bold across an atom | The atom keeps its attributes and gains bold; still one run for the atom | headless |

### Props, tunes, unknown content

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-MOD-50 | Read a prop that was never set | The schema's default | headless |
| QA-MOD-51 | Set a prop to a value of the wrong type through `set_prop` | `None`; nothing changes | headless |
| QA-MOD-52 | Set a prop the type does not declare through `set_prop` | `None`; nothing changes | headless |
| QA-MOD-53 | Load a block of a type the registry does not know, with props, tunes, text and children | All kept; saving gives the same JSON | headless |
| QA-MOD-54 | Load a known block with one unknown prop and one unknown tune | Both kept through edit and save | headless |
| QA-MOD-55 | Edit the text of an unknown block | To decide: allowed as inline text, or refused. Today it draws as text | headless |
| QA-MOD-56 | Set and remove a tune | Stored; removal leaves no empty entry | headless |
| QA-MOD-57 | (After MOD-13) Open a document written with an older prop schema on two replicas and sync | Both read migrated props; neither wrote an operation; versions are equal | headless |

### Snapshots and revisions

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-MOD-58 | Clone a document, apply an operation to the clone | The original is unchanged, block for block | headless |
| QA-MOD-59 | Edit the text of a grandchild | `rev` rises for it, its parent and grandparent, and for no other block | headless |
| QA-MOD-60 | Apply an operation that fails | `revision` and every `rev` are unchanged | headless |
| QA-MOD-61 | Hold 100 snapshots taken between 100 edits of a 10,000-block document | Memory grows by the pieces touched, not by 100 documents | headless |
| QA-MOD-62 | Read a snapshot on another thread while the first applies edits | No lock, no torn read; the reader sees its own revision throughout | headless |
| QA-MOD-63 | Apply `insert_ops` of a document to an empty one with the same registry | Equal documents, same IDs and order | headless |

## Edge cases

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-MOD-64 | An empty document (no blocks) | Every query answers without panic: `flat` is empty, `root` is empty | headless |
| QA-MOD-65 | A block of exactly 1 MiB of text, then one more byte | The first is accepted; the second returns an error and changes nothing | headless |
| QA-MOD-66 | 10,000 runs in one block, then one more | Accepted; then an error | headless |
| QA-MOD-67 | Nesting to depth 32, then a child at 33 | Accepted; then an error | headless |
| QA-MOD-68 | Move a subtree of height 3 under a block at depth 30 | Error (the result would pass depth 32); nothing moves | headless |
| QA-MOD-69 | 50,000 blocks, then one more | Accepted; then an error | headless |
| QA-MOD-70 | Text holding CRLF, a lone CR, a tab, a zero-width joiner, a right-to-left mark, a NUL | Kept byte for byte; boundaries never split a CRLF pair | headless |
| QA-MOD-71 | Text that is one unpaired surrogate when read from JSON | The JSON reader refuses or replaces it; the model never holds invalid UTF-8 | headless |
| QA-MOD-72 | An ID of zero, and an ID of `u128::MAX` | Both valid and distinct; no special meaning | headless |
| QA-MOD-73 | Random sequences of 10,000 primitive operations, a fixed seed | No panic; after each, the inline invariants hold and the tree has no cycle and no orphan | headless |

## IME

The model has no input method code. The one requirement here: an operation produced during composition uses byte offsets on grapheme boundaries like any other (QA-MOD-37, QA-MOD-38). Composition itself is in [qa/ime.md](ime.md).

## Collaboration conflicts

The model is a single value; merging is the store's work. The model must make these true:

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-MOD-74 | Replicas 1 and 2 each insert 1,000 blocks offline, then merge | No two blocks share an ID | headless |
| QA-MOD-75 | A replica restarts from a snapshot and inserts | Its new IDs are above every ID of its own in the snapshot | headless |
| QA-MOD-76 | A snapshot read from another replica replaces a block's type and text (`Document::refresh`) | Reports "changed" only when something differs; the revision rises only then | headless |

## Performance budgets

Counters are asserted in CI; timings are recorded by the report task and written in `docs/status.md`.

| Measure | Budget | How it is checked |
|---|---|---|
| Blocks whose revision changes per text edit | The path to the root, at most 32 | Counter test (QA-MOD-59) |
| Table pieces copied per operation | 1 | Counter test |
| Clone of a 10,000-block document | Constant, no per-block work | Counter test; timing in the report |
| Memory, 10,000 blocks, no images | Under 90 MB whole editor; the model's share recorded | Report |
| `path` of a block | O(depth x siblings) today; to watch at 50,000 flat siblings | Timing in the report |

## Automation

- Covered today in `crates/editor-model/tests/model.rs`: QA-MOD-01 to 05 (in part), 23, 26, 31 to 36, 38 to 40, 44, 45, 58, 59, 63, 65 to 67, 69.
- Covered in `crates/editor-blocks/tests/editing.rs` and `tier_two.rs`: QA-MOD-20, 21, 51, 52.
- Covered in `crates/editor-blocks/tests/formats.rs` and `corpus.rs`: QA-MOD-53, 54 (round trips).
- To add: the ID parsing table (QA-MOD-17 to 19), saturation (16), cycle and bad-index errors (06, 10, 11), the depth check on a move (68), atoms in plain content (47, 48), the threaded read (62), and the random operation run (73) as a property test with a fixed seed.
- To decide before writing: QA-MOD-07, 28, 30, 48, 55.
