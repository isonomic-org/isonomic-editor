# Strategy: Limits, normalization and robustness

## What it is

Documents come from other people: a paste, an import, a remote update, a file written by a newer build. Whatever arrives, the editor ends with a valid document and never panics. Three mechanisms do this: fallible operations, limits, and a deterministic normalize pass. Tests then try to break them.

## Where we stand

Error values, the limits on blocks, depth, text, runs and paste size, and the three normalization rules are done (LIM-02 to LIM-05, LIM-07, LIM-11 to LIM-13, LIM-16 to LIM-22). The gaps are in proof and in telling the person: no property tests, no fuzz targets, no notice when content is left out, and limits against a remote update are untested (LIM-14, LIM-15, LIM-23, LIM-27 to LIM-29). See [features/limits-and-robustness.md](../features/limits-and-robustness.md).

## Design

1. **Errors are values, at every layer.** `Document::apply` returns `ModelError`, the store `StoreError`, the formats `FormatError`, and a command returns `None` when it does not apply. The workspace forbids `unsafe` and denies `todo!` and `dbg!`. Indexing and slicing in new code use the checked forms.
2. **Limits live at the lowest layer.** `Document::apply` checks them, so load, paste, import, remote update and every command pass through the same check and none can forget. Size checks that can be made before parsing (paste bytes) are made first, to bound the parser's work.
3. **Exceeding a limit degrades in a stated way per limit.** Blocks: the first 50,000 in document order are kept. Depth: an insert or move past 32 is refused. Text: an edit that would pass 1 MiB is refused; on load the text is truncated on a grapheme boundary. Runs: marks past the limit are dropped, text kept. Paste: refused whole. The table below in the test plan is the contract.
4. **The person is told.** A document that was truncated on load shows a notice and opens read-only, because saving it would otherwise drop the rest for good. A refused paste says why. This is an `EditorEvent` the host shows; the engine does not draw dialogs.
5. **A remote update is never refused halfway.** The replicated document accepts the whole update, since refusing part would fork the replicas. Limits apply when the snapshot is read from it. A replica over a limit therefore shows less than the replicated document holds and must not write repairs that delete the excess. Until that is tested it is the largest open risk in this area.
6. **Normalization is a pure function with a short rule list.** At least one block; the last block holds text; a child its parent refuses is lifted out after the parent; unknown types are left alone; inline invariants hold by construction. Each rule is local, order-independent and never deletes content, so two replicas repairing the same state produce the same result.
7. **Normalization is bounded.** Only blocks the change touched, and their children, are checked. The store runs at most four passes. A rule that could need more (a table repair) must state its own bound. Work that is not needed for validity (cleaning stale cell keys) runs at idle, never inside a keystroke.
8. **Unknown is not invalid.** A block type, prop, tune or mark this build does not know is kept and passed on. Normalization never touches it. This is what lets a newer and an older build share a document.
9. **The host denies by default.** The editor opens no URL, reads no path and fetches nothing. Links open only for allow-listed schemes (web and mail today), checked when opened, not only when set, since a link can arrive by sync. Images and files resolve only through `Host`.
10. **Pasted HTML goes through an allow-list parser** (when R5 lands): known elements map to blocks and marks, everything else is dropped to its text, scripts and styles are never read.
11. **Tests are hermetic and seeded.** No network, no real timers, no randomness without a fixed seed. A failing random case prints its seed and is added to a fixed list.
12. **Three kinds of proof, in this order.** Property tests (transaction then undo restores; normalization is idempotent; random commands keep invariants). Convergence fuzzing with two and three peers. Fuzz targets for every parser (`from_json`, Markdown, plain text, later HTML) and for `Store::import` and `Store::open`. Inputs that once crashed are kept as fixtures.

## What we take from the references

Sources are in [references/limits-and-robustness.md](../references/limits-and-robustness.md).

- Normalization over dirty nodes with an iteration cap is standard in the reference editors. Ours stops and reports instead of throwing.
- Editors that refuse schema-breaking edits rather than repair them work with one writer and drop content after a merge. Lift, never delete, is the rule for a replicated document.
- "The last block is a text block" is common enough that two reference editors ship it as an extension.
- The replication libraries fuzz with several replicas, random actions and random sync, and keep crashing inputs in the repository. We copy the method one layer up, with commands in place of raw operations.
- A deterministic executor and fake clock in the UI framework's test platform is what makes view tests hermetic; we already rely on it.
- Link protocols as an allow-list, checked on open.

## Order of work

1. Property tests named in B17 (undo restores, idempotent normalization, random commands), with fixed seeds (M1 exit criterion).
2. Settle LIM-06: props by count or by bytes; change the code or the specification.
3. A test that sends an oversized remote update, and the rule in decision 5 made explicit in the store (M2).
4. `EditorEvent` for "content was left out" and read-only on a truncated load (M2).
5. Three-peer convergence fuzz (with [strategy/collaboration.md](collaboration.md)).
6. Fuzz targets for parsers and import, run nightly, not on every pull request (M6, can start earlier).
7. Table limits and the cell-key rule (M3).

## Open questions

- A document over the block limit loads its first 50,000 blocks. Should it instead refuse to open and offer to split, since editing a truncated document is a trap?
- Depth past 32 arriving by sync: lift the excess to depth 32 in the view only, or show a placeholder row?
- Should the 1 MiB text limit count the placeholder characters of atoms and their attributes?
- Is four passes a rule ("normalization must settle in four") or a guard? If a guard, hitting it should be reported.
