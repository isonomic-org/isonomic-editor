# Strategy: Text editing

## What it is

Everything a key press does to text: typing, deleting by character, word and line, splitting a block with Enter, joining with Backspace or Delete, leaving a container from an empty block, converting a block, and indenting. Features: [features/text-editing.md](../features/text-editing.md).

## Where we stand

The headless half is complete for tier 1: TXT-01 to TXT-18, TXT-20 and TXT-21 are done and tested in `crates/editor-blocks/tests/editing.rs`. Deleting to a line's edge (TXT-07) and read-only (TXT-25) are built and wait for a check by hand on macOS. Four things are not built: a soft break (TXT-19), a tab character in code (TXT-22), smart typography (TXT-26) and automatic links (TXT-27). Joining across a block with no text (TXT-23) works and has no test that names it.

## Design

1. **Every edit is a pure command that returns a transaction.** `fn(&Document, &Selection, args) -> Option<Transaction>`, applied by `Store::apply`. `None` means "nothing to do", never an error and never a panic. Reason: rules 1 and 5; the same commands serve the view, tests and agents.
2. **Typing in one block is one `ReplaceText` operation with no scratch document.** The cross-block case builds on a scratch copy through `Builder`. Reason: the hot path must stay under the keystroke budget (B16) at 10,000 blocks, and it does (2.9 ms a frame measured).
3. **The unit of deletion is the grapheme cluster.** `prev_grapheme` and `next_grapheme` live in `editor-model`; a caret is never inside a cluster. Reason: rule 7. A family emoji, a flag or a letter with combining marks goes in one press. Backspace does not take a cluster apart, on any platform (see open questions).
4. **Deleting by word and by line is "select by that unit, then delete the selection".** Word edges come from the model (`prev_word`, `next_word`); line edges come from the view's geometry, because a line is a drawn thing. Reason: one removal path, so marks, joins and undo behave the same for every unit.
5. **A split keeps the ID on the block that keeps the text before the caret.** The tail goes to a new block with a fresh ID. At offset 0 of a block with text, an empty block is inserted above and the text keeps its block and ID. Reason: rule 2, and anchors, comments and links to the block stay with the text the person sees as "this block".
6. **A split's new block is created with its text in the same operation.** `InsertBlock` carries a `BlockDraft` with the tail. Reason: rule 6; two peers must never create the same sub-object lazily.
7. **Lists continue, everything else falls back to a paragraph.** Bulleted, numbered and to-do items split into the same type (a new to-do is unticked). A heading, quote, callout or toggle splits into a paragraph. A block with children takes the tail as its first child when its child policy allows. Reason: it matches what people expect from the reference editors and keeps outline structure.
8. **Leaving a container is two steps, always in the same order: lift, then become a paragraph.** Enter or Backspace in an empty nested block lifts it one level; at the top level it becomes a paragraph. Backspace at the start of a block with text first unwraps (to a paragraph), then joins. Reason: B8; each press undoes one visible level of structure, and the order is deterministic.
9. **A join moves the text and the children of the block after into the block before, and removes the block after.** The surviving block keeps its type and ID. Reason: the caret's block is the one that goes away, as in the reference editors; children are lifted, not deleted (B8: nothing is dropped).
10. **Code is plain text: Enter is a newline, and typing is `Intent::Typing`.** The block leaves only through an explicit conversion or by arrowing out. A tab character (TXT-22) will be an insert when the caret is in code and no block selection exists.
11. **A soft break is a newline character inside rich text, not a new node type.** Proposed for TXT-19: `"\n"` in `InlineText`, drawn by the text seam as a line break, written to Markdown as a hard break. Shift-Enter inserts it in Document; in Compact with `SubmitPolicy::Submit`, Shift-Enter keeps splitting the block as it does today. Reason: no new sub-object, no schema change, and motion by line already asks geometry.
12. **Coalescing is by intent, decided by the command.** Typing joins the previous typing step; Enter, a delete of a selection, an input rule and a conversion each start a step. Reason: B5; the person, not a timer, defines an undo step, and tests stay hermetic (rule 10).
13. **Typography and automatic links are input rules, off by default.** Each firing is its own undo step, so one undo gives back what was typed. Reason: B6; a rule that cannot be undone alone is a bug.
14. **Limits clamp, they do not refuse silently.** Typing past 1 MiB in a block inserts nothing and the view may say so; a paste is truncated (B19).

## What we take from the references

See [references/text-editing.md](../references/text-editing.md).

- Backspace and Enter are ordered chains of small commands, each tried in turn. Ours are written as branches inside `split_block` and `join_backward`; when a third extension point needs to add a link in the chain (tables at M3), we split them into a chain as the references do.
- The block editors among the references document which half of a split keeps the ID and props. We keep the ID with the head, as they do, and add the rule for offset 0.
- Deleting "a character" by code point is the most common defect in the reference editors' issue lists. We delete by cluster in the model and test with emoji sequences.
- A structural split in a replicated tree duplicates text if two peers split the same block at once and each copies the tail. The reference bindings show both outcomes. Our split deletes the tail range and inserts a new block with the tail; see the collaboration cases in the test plan for what merges and what is accepted.
- The native editors group typing into undo steps by time. We group by intent and never by time.

## Order of work

1. M1: add tests that name TXT-23 (join across a divider, a table of contents) and typing at the text limit (TXT-24).
2. M1: check TXT-07 and TXT-25 by hand on the Intel Mac; mark done.
3. M2: tab in code (TXT-22), with Shift-Tab removing one level of leading indent.
4. M2: soft break (TXT-19) once the open question below is decided; Markdown and HTML mapping with golden files.
5. M4: typography and automatic links as registered input rules (TXT-26, TXT-27).
6. M5: re-run the split and join collaboration cases against two real replicas through S1.

## Open questions

- Soft break: is a newline inside a paragraph allowed in the canonical JSON, or does Shift-Enter stay a split everywhere? The strategy proposes the former.
- Should Backspace after a composed letter (base plus combining mark) remove only the mark, as some platforms do, or the whole cluster? We remove the cluster today.
- When two peers split the same block at the same offset, both tails survive as two blocks. Accept, or detect and merge in normalization? Detection must be deterministic (rule 8).
- Should Enter at the end of a heading inside a toggle heading make a paragraph child or a sibling? Today the child policy decides.
