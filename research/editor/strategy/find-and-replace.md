# Strategy: Find and replace

## What it is

Searching the document's text, showing every match, stepping through them, and replacing one or all. It is the first decoration source in the editor and the first feature that must scale with document size without touching the frame time.

## Where we stand

Literal, case-insensitive search inside blocks works with shading, stepping, a count, refresh after edits, and replace as one transaction (FND-01 to FND-25). It runs on the main thread and searches the whole document after every edit (FND-27, FND-28). Options are missing: case, whole word, regular expressions, in selection (FND-29 to FND-33).

## Design

1. **A query is a value.** `Query { text, case_sensitive, whole_word, regex, within: Option<range of blocks> }` in `editor-commands`. `find_text(doc, &query)` is a pure function from a snapshot to matches. The view holds the query and the result; nothing about search is stored in the document.
2. **A match is `(BlockId, byte range)` on grapheme boundaries.** The same unit as a selection, so a match can be selected, shaded and replaced with no conversion. A candidate whose ends fall inside a grapheme is not a match.
3. **Matches live inside one block.** Blocks are the unit of text. A query holding a line break matches nothing today; cross-block matching (FND-32) is a later, explicit option that matches the end of one block's text and the start of the next and replaces by a join.
4. **Search is by block and incremental.** Results are kept per block with the block revision they were computed at. After a transaction or a remote import only blocks named in the change summary are searched again; removed blocks drop their matches. This makes refresh cost follow the edit, not the document (FND-28).
5. **The full search runs off the main thread.** Opening the bar or changing the query starts a search over an immutable snapshot on a background task. The visible range is searched first, synchronously, so shading under the user's eyes is instant; the rest fills in and the count updates. A newer query cancels an older search. Results for a snapshot older than the current one are reconciled through rule 4. This is rule 16 of B2.
6. **Matches are decorations.** They are background ranges per leaf for the rows in view, never marks. The selected match is the selection itself, so every command that works on a selection works on a match. Other styles come with R2.
7. **Stepping is relative to the selection.** Next is the first match after the selection's end in document order, wrapping to the first. Order comes from block paths, not from walking the tree per step. Selecting a match opens any collapsed toggle around it and scrolls only as far as needed.
8. **Replace is a pure command over a list of matches.** `replace_matches(doc, matches, with)` validates each match against the snapshot it is given (`replaceable_matches`), skips what is stale, and builds one transaction with `Intent::Command`. Replace all is one undo step and one change summary. The count shown is the count replaced.
9. **Replacement text takes the marks of the first replaced character.** In plain content it stays plain. With regular expressions, `$1` style groups expand in the replacement; the mark rule is unchanged.
10. **Regular expressions need a decision on dependencies.** Headless crates may depend only on the allow-list. Either a regex crate is added to the allow-list for `editor-commands` (it must build for WebAssembly, be linear-time and take a size limit on the compiled program), or the matcher is passed in by the view as a trait object. Recommendation: allow-list one linear-time crate, with a compile size limit and no look-around, so a hostile query cannot hang the editor.
11. **Case and width folding are simple and stated.** Default: ignore case by full Unicode lower-casing, as today. Options, later: fold diacritics and width. No locale-specific rules.
12. **Limits.** A query longer than 1,000 bytes is cut. Matches kept are capped (propose 100,000); past the cap the count reads "more than". A search never allocates in proportion to the document beyond the match list.
13. **ReadOnly finds and does not replace.** The replace field and buttons are not drawn; the commands are refused at the store's door all the same.

## What we take from the references

See [references/find-and-replace.md](../references/find-and-replace.md).

- The best headless model is a query value with `find next`, `find previous` and a replacement expander, kept apart from the plugin that shows matches. Decision 1.
- Replace all walks matches from the end, or uses positions that follow edits, and is always one transaction.
- The search bar in the code editor built on our UI framework searches on a background task and lets the latest query win. Decision 5 copies that and adds visible-range-first.
- That editor stores highlights as anchors in a layer keyed by owner. Our matches per block with revisions are the cheaper form of the same idea, since a block is the unit of change.
- One Rust editor keeps matches as regions and updates only the edited range. Decision 4.
- Activating a match inside folded content unfolds it everywhere we looked. We open toggles.
- Decorations that arrive after the text changed are a known source of wrong highlights; revisions per block are the guard.

## Order of work

1. Check replace by hand on macOS (M2).
2. Query value with case and whole word; options in the bar (M2).
3. Per-block results with revisions; incremental refresh from the change summary (M2).
4. Background search with visible-first and cancellation; counters for blocks searched (M2, exit criterion for budgets at 10,000 blocks).
5. Hide replace in ReadOnly; a test (M2).
6. Regular expressions after the dependency decision (M3).
7. Search in selection; scrollbar markers (M3).
8. Atom labels in searched text (M3, with mentions).
9. Cross-block matches (later).
10. Feed the same matcher to the engine-side full-text consumer through the change feed (M5).

## Open questions

- Regex dependency: allow-list a crate in `editor-commands`, or inject the matcher from the view?
- When the selected match is edited away by a remote peer, does the selection move to the next match or stay as a caret?
- Should Replace all ask before changing more than some number of matches?
- Does the bar keep its query when closed and opened again without a selection?
- Should the default be "smart case" (case-sensitive only when the query has an upper-case letter), as one reference does?
