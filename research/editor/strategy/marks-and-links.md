# Strategy: Marks and links

## What it is

Marks are inline formatting over ranges of a block's text: bold, italic, underline, strike, inline code, link, highlight and text color. A link is a mark with an address. Later marks carry comment anchors and suggestions. Features: [features/marks-and-links.md](../features/marks-and-links.md).

## Where we stand

The eight marks, their toggle rule, pending marks, edge behavior and the link bar are built (MRK-01 to MRK-11, MRK-13 to MRK-16). Color and highlight work and wait for a check by hand (MRK-22 to MRK-27). Not built: exclusion (MRK-12), autolink (MRK-18, MRK-19), a hover card (MRK-20), a background color picker (MRK-24), clear formatting (MRK-30), inline Markdown rules (MRK-31), comment and suggestion marks (MRK-38, MRK-39).

## Design

1. **A mark is a kind plus an optional value, held in runs.** `Marks` is a small struct, not a set of objects, so two runs compare with one equality and the run invariants (no empty run, no equal neighbors, full cover) are cheap to keep. Reason: normalization must be deterministic and a no-op on a valid document (rule 8).
2. **One value per kind per character.** A character has at most one link, one highlight and one color. Setting a color replaces the one before. Reason: last writer wins per key merges without a repair step.
3. **Edge behavior is a property of the kind, fixed for all documents.** `MarkKind::expands` is false for link and code and true for the rest. The store registers the same rule with the replication library when the document is made. Reason: two replicas must agree on what a character typed at an edge gets, or they diverge.
4. **Exclusion is declared beside expansion, and enforced in the command and in normalization.** Add `MarkKind::excludes`: inline code excludes every mark but link. `toggle_mark` removes excluded marks in the same transaction, and normalization strips them from runs a remote merge produced. Reason: a merge can produce bold code even if no command does.
5. **Pending marks belong to the view state, not the document.** They are set by a toggle at a caret, used by the next insert and dropped by any selection change. Reason: nothing is written until text exists, so undo and sync see one step.
6. **The toggle rule reads the whole selection.** Remove only when every selected character in rich text has the mark; otherwise add to all. Blocks with plain or no text are skipped. One transaction, one undo step, whatever the number of blocks.
7. **Links are stored as given and opened only through an allow-list.** The document keeps the address text. Opening checks the scheme (`https`, `http`, `mailto`, and `#block-` inside the document). When `Host` exists, opening goes through `Host::open_link` and the engine opens nothing itself (specification B13).
8. **Autolink is an input rule and a paste rule, each its own undo step.** After a space or Enter, the word before the caret is linked if it parses as an address with an allowed scheme or a bare domain. Undo takes the link away and leaves the text. Pasting one address over a selection links the selection. Both are pure commands in `editor-commands`.
9. **Colors are names, never values.** The document keeps `red` or `default`; the view resolves a name to a token of the theme. An unknown name is kept and drawn as ordinary text. Reason: tokens only in view code (rule 12), and documents survive a theme change.
10. **Clear formatting removes every mark but link** over the selection in one transaction; a second command removes links. Reason: people clear styling far more often than they mean to drop links.
11. **Comment and suggestion marks are marks with an ID value and never expand.** Threads live beside the document (B20); the mark only anchors. Many threads can cover a character, so this kind is the one exception to decision 2: its value is a sorted list of IDs, merged as a set.
12. **Limits.** 10,000 runs per block. A paste or remote update over the limit keeps the text and drops the marks past the limit, in order. No panic (rule 1, rule 9).

## What we take from the references

See [references/marks-and-links.md](../references/marks-and-links.md).

- Declare inclusive edges and exclusion in the schema of the mark, not in each command. We have the first; decision 4 adds the second.
- Keep stored marks on the editor state and clear them on any other change. We do.
- Fix expand behavior per key for the whole replicated document. The replicated rich text designs that let each edit choose its own expansion make merges harder to predict.
- Autolink belongs after a word boundary and must be undoable on its own; trailing punctuation and space stay out of the link.
- A floating link editor has three states (show, edit, closed) and Escape always returns the keys to the text.
- Suggestion marks come in three kinds: inserted, deleted, changed. The deleted text stays in the document until accepted.

## Order of work

1. Check MRK-17, MRK-22 to MRK-29 by hand on macOS (M2).
2. Exclusion in the model, the command and normalization, with a convergence case (M2).
3. Autolink on type and on paste, and paste of an address over a selection (M2).
4. A highlight color row beside the text color row, reusing `colors.rs` (M2).
5. Clear formatting, with a key (M2).
6. Inline Markdown input rules for bold, italic, strike and code (M2, with the extension point for input rules settled before M4).
7. Link opening through `Host` (M3, with `Host`).
8. Link hover card (M3).
9. Comment anchors and suggestion marks (M5).

## Open questions

- Does inline code exclude link? The reference editors differ. Proposed: code keeps link.
- Should underline survive Markdown as `<u>`, as today, or be dropped for strict Markdown readers?
- Which key clears formatting on macOS: Command-Backslash is the common choice.
- Should a bare domain (`example.com`) autolink, or only text with a scheme?
- Text color in Markdown is dropped today. Is an HTML span acceptable once HTML import exists?
