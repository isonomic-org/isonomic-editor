# Test plan: Find and replace

## Scope

The search bar, matching, shading, stepping, the count, replace and replace all, refresh after edits, and the planned options. Features: [features/find-and-replace.md](../features/find-and-replace.md). Design: [strategy/find-and-replace.md](../strategy/find-and-replace.md). Cases for options not built (case, whole word, regular expressions, in selection, background search) are marked "when built".

## Setup

- Fixtures: `corpus/tour.md`; `find.md`, to add: the word "the" in a paragraph, a heading, a list item, a quote, a code block, a callout, a toggle's child, split across a bold run ("t**h**e"), and upper-case forms; a 10,000-block document where every block holds "fox"; a document of one empty paragraph.
- Presets: Document; ReadOnly and Compact where named.
- Platforms: Linux headless windows on both backends (`view`); `crates/editor-blocks/tests` (`headless`); Intel Mac and Apple Silicon by hand (`hand`).
- Unless said otherwise the bar is opened with Command-F (Control-F off macOS).

## Cases

### Opening and closing

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-FND-01 | Command-F with a caret | Bar opens, empty; the keyboard is in the query field; no shading | view |
| QA-FND-02 | Select "fox" inside one block; Command-F | Bar opens with "fox"; matches shaded; the selected text is the current match | view |
| QA-FND-03 | Select text across two blocks; Command-F | Bar opens empty (the selection is not inside one block) | view |
| QA-FND-04 | Escape | Bar closes; shading gone; the last match stays selected; the keyboard is in the text | view |
| QA-FND-05 | Command-F twice | One bar; the keyboard is in the query field; the query is selected for overtyping (to pin) | view |
| QA-FND-06 | Close, then open again with a caret | To decide: the old query is kept or cleared; pin today's behavior | view |
| QA-FND-07 | Open the bar with the insert menu, block menu or link bar open | That popover closes; the bar opens | view |
| QA-FND-08 | Bar open; click in the text; type | Typing goes to the text; the bar stays; matches refresh | view |

### Matching

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-FND-09 | Query `the` over `find.md` | Every "the", "The", "THE" in every block kind with text, in document order | headless |
| QA-FND-10 | Query `aa` over "aaaa" | Two matches, 0..2 and 2..4 | headless |
| QA-FND-11 | Query `the` where "t**h**e" spans three runs | One match across the runs | headless |
| QA-FND-12 | Query in a code block's text | Found | headless |
| QA-FND-13 | Query `straße` against "STRASSE", and `ss` against "ß" | Pin: lower-casing is per character, so the first does not match unless folding is added; no panic | headless |
| QA-FND-14 | Query `i` against "İ" (dotted capital, lowers to two characters) | The whole character matches only a two-character needle; match ends are character boundaries | headless |
| QA-FND-15 | Query `e` against "é" written as e plus a combining accent | No match: the end would fall inside a grapheme | headless |
| QA-FND-16 | Query a single flag emoji against a run of four flags | Two flags apart are found at grapheme boundaries only; never half a flag | headless |
| QA-FND-17 | Empty query | No matches; the count is empty; nothing is selected | headless |
| QA-FND-18 | Query of white space only | Matches spaces (pin) | headless |
| QA-FND-19 | Query holding a new line | No matches (a match lies inside one block) | headless |
| QA-FND-20 | Query equal to a block's whole text | One match, 0..len | headless |
| QA-FND-21 | Text in a divider or a table of contents (no text) | Skipped | headless |
| QA-FND-22 | Text inside an unknown block type | Found (drawn as text) | headless |
| QA-FND-23 | Case-sensitive on (when built): `The` | Only "The" | headless |
| QA-FND-24 | Whole word on (when built): `he` | Not found inside "the"; found in "he said"; boundaries by word class, with CJK text pinned | headless |
| QA-FND-25 | Regular expression (when built): `f(o+)x`, an invalid pattern, a pattern that matches empty | Matches; an error shown in the bar and no matches; empty matches are skipped | headless |

### Stepping, count, scrolling

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-FND-26 | Caret in block 5; type `fox` | The first match at or after the caret is selected; the count shows its index and the total | view |
| QA-FND-27 | Enter; Command-G | The next match each time | view |
| QA-FND-28 | Enter on the last match | Wraps to the first | view |
| QA-FND-29 | Shift-Enter; Command-Shift-G; from the first match | The match before; wraps to the last | view |
| QA-FND-30 | Type a query with no match | "0" or "no matches" (pin the text); the selection is unchanged | view |
| QA-FND-31 | The next match is 3,000 rows below | The view scrolls so the match is visible; only rows in view are drawn | view |
| QA-FND-32 | The next match is inside a collapsed toggle's child | The toggle opens; the match is selected and visible | view |
| QA-FND-33 | The match is in a toggle nested in a collapsed toggle | Both open | view |
| QA-FND-34 | Command-G with the bar closed after a search | To decide: steps through the last query or does nothing | view |
| QA-FND-35 | Move the caret by hand between two matches; Enter | Goes to the first match after the caret | view |
| QA-FND-36 | Shading in light and dark themes; the current match against the others | Tokens only; the current match is distinguishable (it is the selection) | hand |

### Replace

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-FND-37 | A match selected; type `cat`; press Replace | That match becomes "cat"; the next match is selected; the count drops by one | view |
| QA-FND-38 | No match selected (the caret was moved); Replace | The next match is selected; nothing changes | view |
| QA-FND-39 | Enter in the replace field | As Replace; the keyboard stays in the field | view |
| QA-FND-40 | Replace all with 12 matches | All 12 changed; the bar reports 12; one undo step restores all 12 and the selection | view |
| QA-FND-41 | Replace all, then undo, then redo | Document equal to after the replace | headless |
| QA-FND-42 | Replace a bold match | The replacement is bold | headless |
| QA-FND-43 | Replace a match that starts plain and ends bold | The replacement is plain (marks of the first character) | headless |
| QA-FND-44 | Replace a match inside a link | The replacement keeps the link | headless |
| QA-FND-45 | Replace in a code block | Plain; no marks | headless |
| QA-FND-46 | Replace with nothing | The match is deleted; an emptied block stays as an empty block | headless |
| QA-FND-47 | Replace `fox` with `foxfox`, Replace all | Each match replaced once; no loop; the count is the old count | headless |
| QA-FND-48 | Replace `a` with `b` in "aaa", one at a time | Three presses; after each the next "a" is selected | view |
| QA-FND-49 | Replacement text holding a new line | To decide: refused, or inserted as text in the same block; never a split by replace | headless |
| QA-FND-50 | Replacement that would pass the text-per-block limit | That match is skipped and not counted, or the transaction is refused; the document stays valid | headless |
| QA-FND-51 | The caret after Replace all | After the last replacement | headless |
| QA-FND-52 | Replace buttons | Pointing hand, hover and press wash; disabled look when there is no match (to pin) | hand |
| QA-FND-53 | Regular expression replace with `$1` (when built) | Groups expanded; `$$` is a dollar sign | headless |

### Refresh after edits

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-FND-54 | Bar open on `fox`; type "fox" in the text | The count rises by one; the new match is shaded | view |
| QA-FND-55 | Delete a block holding three matches | The count drops by three | view |
| QA-FND-56 | Undo a replace all | The matches return and are shaded | view |
| QA-FND-57 | Type inside the current match so it no longer matches | It is no longer a match; the selection stays a caret where the typing is | view |
| QA-FND-58 | Turn a paragraph with a match into a code block | Still matched | view |
| QA-FND-59 | Incremental refresh (when built): edit one block of 10,000 | One block searched again (counter) | view |

## Edge cases

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-FND-60 | Search in a document of one empty paragraph | No matches; Replace all reports 0 | headless |
| QA-FND-61 | A match at offset 0 of the first block and at the end of the last block | Both found, selected and replaced | headless |
| QA-FND-62 | A 1 MiB block holding 100,000 matches | Found without a panic; time recorded; the match cap applies when built | headless |
| QA-FND-63 | 50,000 blocks | Search completes; the frame budget holds once search is off the main thread | view |
| QA-FND-64 | A 2,000-character query | Accepted or cut by rule; no panic | headless |
| QA-FND-65 | `replace_matches` given a match for a block that is gone | Skipped | headless |
| QA-FND-66 | Given a range past the text, off a grapheme boundary, empty, or overlapping the one before | Each skipped; the others replaced | headless |
| QA-FND-67 | Given matches out of document order | Replaced by block in first-appearance order and by offset; result independent of input order | headless |
| QA-FND-68 | ReadOnly: find, step, Replace, Replace all | Find and step work; nothing is replaced; no undo step | view |
| QA-FND-69 | A preview (saved top): find | Works over the top only; the swap to the whole document refreshes the matches | view |
| QA-FND-70 | Compact preset | Find works as in Document (to confirm a composer wants a bar at all) | view |
| QA-FND-71 | The atom placeholder character in text | Not matched by an ordinary query; a query for the placeholder itself is pinned | headless |
| QA-FND-72 | Right-to-left text and mixed direction | Matches by logical order; the shading covers the right glyphs | hand |
| QA-FND-73 | Text with CRLF pasted earlier as paragraphs | No match spans what was a line break | headless |
| QA-FND-74 | Window narrower than the bar | The bar's fields shrink or wrap; the buttons stay reachable | hand |

## IME

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-FND-75 | Compose Japanese text in the query field | The search runs on committed text, or on the marked text as it changes (pin one); Enter that commits does not step to the next match | hand |
| QA-FND-76 | Compose in the replace field; Enter | The first Enter commits; the second replaces | hand |
| QA-FND-77 | Bar open; compose in the document inside a shaded match | Shading follows the store's text; the composing range is drawn over it; matches refresh at commit, as one undo step | hand |
| QA-FND-78 | Search for a Korean syllable while the document holds the same text as separate jamo | No match unless normalization is added; pin and document it | headless |
| QA-FND-79 | Full-width and half-width forms of the same query | Different unless width folding is on (when built) | headless |
| QA-FND-80 | Press Replace all during a composition in the document | The composition is committed or cancelled first; the replace is its own undo step | hand |

## Collaboration conflicts

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-FND-81 | A has the bar open; B types a new "fox" | A's count rises and the new match is shaded after the import | view |
| QA-FND-82 | A has match 3 selected; B deletes the block holding it | A's selection settles on a valid position; the count drops; no panic | view |
| QA-FND-83 | A has match 3 selected; B inserts text before it in the same block | A's selection (anchors) still covers the match; the shading has moved with it | view |
| QA-FND-84 | A presses Replace all with a stale match list while B's edit has just arrived | Stale matches are skipped by `replaceable_matches`; the reported count is what was replaced | view |
| QA-FND-85 | A replaces all "fox" with "cat" while B, offline, types "fox" in a new block; then sync | B's new "fox" remains; both converge; A's bar, if open, shows one match | headless |
| QA-FND-86 | A replaces "fox" in block X while B edits the same word to "fax" concurrently | Both converge to the store's merge of the two text edits; the result is the same on both and is valid; record the merged text in the test | headless |
| QA-FND-87 | A replaces all; B undoes B's own earlier typing | Undo is local only: A's replacements stay; B's text is removed | headless |
| QA-FND-88 | A replaces all, B replaces all with another word, concurrently, three replicas, updates in random order | All replicas equal after normalization | headless |
| QA-FND-89 | B turns a toggle holding A's current match into a paragraph | A's match stays selected and its row is shown | view |

## Performance budgets

| Measure | Budget | How it is measured |
|---|---|---|
| Keystroke in the query field to frame, 5,000 blocks | p95 under 8 ms on the Intel Mac. Holds only once the full search is off the main thread | `frames` example with a find step |
| Keystroke in the document with the bar open, 10,000 blocks | p95 under 8 ms; blocks searched per keystroke: 1 | Counter test (when FND-28 is built) |
| Full search of 10,000 blocks | Off the main thread; first shading of the visible rows in the same frame | Counter: blocks searched on the drawing thread is at most the rows in view |
| Replace all of 10,000 matches | One transaction; under 150 ms; one frame after | `bench` example; undo steps counted |
| Apply a remote update of 100 operations with the bar open | Under 4 ms plus search of the changed blocks only | Counter |
| Memory for matches | Bounded by the match cap | Unit test |

CI asserts counters, not timings. Timings go in `docs/status.md`.

## Automation

Covered today: QA-FND-02, 26 to 29, 54 (`crates/editor-gpui/tests/find.rs`); 37 to 40, 68 in part (`crates/editor-gpui/tests/replace.rs`); 40 to 47, 65, 66 (`crates/editor-blocks/tests/replace.rs`); 32 (`crates/editor-gpui/tests/tier_two.rs`).

To add: a headless `find.rs` in `crates/editor-blocks/tests` for 09 to 22 and 60 to 67 with the `find.md` fixture; a property test that every match returned is on grapheme boundaries, lies inside its block, and that replace all followed by undo restores the document; view cases for 01 to 08 and 55 to 58; two-store view cases for 81 to 84 and 89; convergence cases for 85 to 88 beside `convergence.rs`; a counter for blocks searched once incremental search lands.
