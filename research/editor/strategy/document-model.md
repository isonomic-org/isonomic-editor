# Strategy: Document model

## What it is

The value every other part reads: a tree of blocks with stable IDs, typed props, tunes, and inline text with mark runs and atoms. It lives in `editor-model`, depends on nothing else here, and names no UI, replication, file or network code.

## Where we stand

The tree, IDs, content kinds, child policies, inline text and its invariants, snapshots, revisions and the primitive operations are done (MOD-01 to MOD-09, MOD-17 to MOD-23). Atoms are modeled but not drawn (MOD-10). Tunes are stored but none is defined (MOD-14). Prop migration and the table model are missing (MOD-13, MOD-25). See [features/document-model.md](../features/document-model.md).

## Design

1. **Blocks are addressed by ID, never by path.** A path changes under every concurrent edit; an ID does not. Positions, selections, links to blocks, comments and agent edits all name a block ID. Paths are computed on demand for ordering only (`Document::path`).
2. **The model issues the IDs.** An ID is the replica number in the high 64 bits and a counter in the low 64. `SeqIds::observe` moves the counter past every ID seen on load or import, so an ID is never reused even after a crash that lost the counter. A paste or a duplicate always takes fresh IDs; a split keeps the ID on the first half.
3. **Nesting is children, with no container nodes.** A list item is a block; a nested item is its child. This removes a whole class of repair rules (empty lists, lists inside lists without an item) and makes indent and outdent a single move. Numbering is computed at render.
4. **Three child policies only.** None, any, or a fixed set. Enough for every block in the specification, and simple enough that "lift an illegal child out" is always a legal, deterministic repair on every replica.
5. **Inline text is flat text plus runs.** One string and a list of runs that cover it exactly, with no empty run and no two equal neighbors. Every constructor goes through `InlineText::from_runs`, so no caller can build an invalid value. A flat string maps directly onto the replicated text object and onto the text seam.
6. **An atom is one placeholder character.** Offsets stay plain byte offsets, a caret steps over an atom as over a character, and the replicated text needs no second kind of element. The atom's attributes ride on a non-expanding mark over that character.
7. **Offsets are UTF-8 bytes on grapheme boundaries.** The model rejects an offset inside a code point and commands never produce one inside a grapheme cluster. Other units exist only inside `editor-store` and at the input method boundary.
8. **Snapshots share structure.** The node table is split into pieces; a clone shares them all and an edit copies one. A reader on another thread (search, export, background save) holds a snapshot at no cost to the writer.
9. **A revision per block, stamped up the path.** The view caches each block's projection by revision, and a container knows something under it changed without walking it.
10. **Unknown is kept, not dropped.** Unknown block types, props and tunes survive load, edit, sync and save untouched. A newer peer's content must never be destroyed by an older one.
11. **Props migrate on read.** A migration is a pure function from old props to new, run when props are read. Nothing is written on load, so two machines opening an old document produce no edits and no conflict. This needs each block to keep the schema version its props were written at; that field is the first step.
12. **Every operation is fallible and atomic.** `Document::apply` returns an error value and leaves the document as it was. Limits (blocks, depth, text bytes, runs, props) are checked here, at the lowest layer, so no path can skip them.
13. **Tables are a block with ID-keyed cells,** not a tree of row and cell blocks. Rows and columns are ordered lists of IDs; cells are keyed by (row, column). A concurrent row insert and column insert then merge with no repair. See [strategy/tables.md](tables.md).

## What we take from the references

Sources are in [references/document-model.md](../references/document-model.md).

- Persistent values replaced by each transaction, from the reference editors' state design: readers never see a half-applied edit.
- Block specs with typed, defaulted props, from the block editors built on a general tree. We keep their shape and drop their wrapper nodes.
- What not to do: IDs added as attributes and repaired after the fact, and migrations that write into a shared document on open.
- Text summarized in several units at once is the known answer if unit conversion ever shows in a profile; today conversion is linear per block and blocks are capped at 1 MiB.

## Order of work

1. Keep the props' schema version on each block, in the model, the store and the JSON (M2). Unblocks MOD-13.
2. Prop migration on read, with a test that opening an old document on two replicas produces no operations (M2).
3. Define the first tunes (alignment, background) so MOD-14 has something to carry (M2).
4. Table model with `RowId` and `ColumnId` (M3).
5. A WebAssembly build of the headless crates in CI (M4), since third-party tools will depend on it.
6. Freeze the registry interface (M4).

## Open questions

- Does a block conversion keep props the new type does not declare, so that converting back restores them? Today unknown props are kept on load; conversion is not specified.
- Should the schema version be per block or per (block, type), given that a conversion changes the type?
- The code limits props to 256 entries per block; the specification says 64 KiB per block. One of them should change.
