# Strategy: Accessibility and languages

## What it is

Making the editor usable without sight, without a pointer, with large text, with reduced motion, and in every script: roles, names and states for assistive technology, announcements, keyboard-only use and focus order, exposing the focused text to screen readers, bidirectional text, grapheme clusters, scripts without spaces, spell-check, contrast and translated strings. Features: [features/accessibility-and-languages.md](../features/accessibility-and-languages.md).

## Where we stand

The text foundations are right: nothing splits a grapheme cluster, search folds case by Unicode rules, and every color comes from a token (A11-19, A11-23, A11-25). Keyboard-only use covers editing but not all of the chrome (A11-09 to A11-13). Nothing sets a role or a name (A11-01 to A11-05), nothing is announced (A11-07, A11-08), and the focused text is not exposed (A11-14, A11-15), which waits on R6. Right-to-left text is laid out by the component library and unverified; visual caret motion waits on R4 (A11-16 to A11-18). Spell-check, reduced motion, measured contrast and translation are not started.

The specification puts roles and focus order at M1 and full coverage at M6. M1 is otherwise nearly complete, so the role work is late.

## Design

1. **Accessibility is carried by elements, so every row is an element with a role, a name and state.** The view already builds one element per visible row. It gains: heading with level, list item with position and level, to-do with checked state, toggle with expanded state, code with its language, quote, divider as a separator, and a generic group for unknown types. Reason: B15; it needs no request to another repository and can ship now.
2. **Names are derived, not stored.** A row's name is its type's name plus the block's text, cut to a stated length. Nothing about accessibility enters the document. Reason: rule 5; two peers must not differ because one has a screen reader.
3. **Flat blocks present as lists.** A run of sibling list items of one type is exposed as a list with each item's position in the set and nesting level, computed by the same pass that computes numbers. Reason: the model has no list containers (B4), but a screen reader user needs "3 of 7, level 2".
4. **Only visible rows exist as elements; the tree says so.** Rows outside the viewport are not in the accessibility tree. The editor element exposes the total row count and the first visible index where the framework allows it. Reason: B9 draws only rows in view; building 10,000 nodes per frame breaks the budgets.
5. **Announcements are events from the view, sent through one function.** Block moved up or down, block turned into a type, toggle collapsed or opened, to-do ticked, "match 3 of 12", "replaced 5", paste of N blocks, undo and redo. The function takes a message key and arguments; the component library or host speaks it. Reason: B15; one choke point is testable (tests assert the events) and translatable.
6. **Everything a pointer can do has a key.** Additions: open the block menu for the caret's block or the block selection; tick a to-do (the existing convert keys do not); open the code language list; move focus into a table of contents and activate an entry; drop is covered by the move keys. Reason: A11-09; drag and drop can never be the only way.
7. **One tab stop per group, arrows inside.** The editor text is one stop. The search bar's fields and buttons are stops in visual order. The format toolbar, block menu and insert menu are reached by their keys, move with arrows, and return focus to the text with the selection unchanged on Escape or after acting. Tab inside the text indents; it never leaves the editor. Reason: the roving pattern used by the references; Tab is taken, so Escape and the group keys must always get a person out.
8. **Focus is always visible.** The row or button the keys are on has a focus mark from tokens, distinct from hover and from selection.
9. **The focused leaf is exposed through R6, reusing the text input contract.** Text for a range, the selection, and bounds for a range are already implemented for input methods. R6 asks the component library to expose the same three for the leaf that holds the caret. Until then a screen reader hears row names and announcements, not characters. Reason: B15; we do not build a second accessibility tree beside the framework's.
10. **Direction is per block, detected from its text, never stored unless a person sets it.** The first strong character decides the base direction; the row mirrors: marker, indentation and handle move to the other side, and alignment follows. A tune can force a direction later. Reason: mixed documents are normal; storing a detected value would make peers write on open (B4: migrations and derived values are never written back).
11. **Offsets stay logical; motion becomes visual when R4 lands.** Positions, selections and commands never change. Only Left, Right and their Shift forms ask the geometry for the visually next cluster and an affinity. Home and End already ask geometry. Until R4, Left and Right are logical and documented as such. Reason: rule 7; the model must not know about direction.
12. **Words and lines come from Unicode rules.** Word motion and double click use Unicode segmentation, which handles scripts without spaces to the standard's default level; line breaking belongs to the text system. We do not add dictionaries. Reason: headless crates may depend only on the allow-list (rule 3).
13. **Spell-check is a decoration source the host supplies.** The editor gives a host the text of changed blocks through the change feed and takes back ranges with a kind; it draws them with the R2 underline and offers the host's suggestions in a menu. Ranges are held as anchors. Nothing is stored. Reason: B15 and B9; the editor reads no dictionary and touches no network (rule 3).
14. **Reduced motion and contrast are token and setting questions.** When the system asks for reduced motion the caret is solid and scrolling to a revealed row does not animate. Selection, highlight, placeholder and focus colors must meet a ratio we write down (proposed: 4.5 to 1 for text, 3 to 1 for marks against their background) in both themes; where they do not, that is a request to the component library's tokens, not a raw color here (rule 12).
15. **Strings live in one table keyed by name.** Placeholders, type names, button names and announcement messages. The host supplies translations; English is the default. Reason: A11-28; announcements are useless untranslated.

## What we take from the references

See [references/accessibility-and-languages.md](../references/accessibility-and-languages.md).

- One block editor among the references solves exactly our list problem, flat items presented with list semantics, and has a live announcer its commands call. We take both shapes.
- The roving tab stop, focus trap and focus return hooks in the references are the pattern for point 7.
- The web editors get character-level screen reader support from the platform because the platform owns the text. A native editor must expose it. The UI framework has an accessibility tree and an example; R6 is the missing piece for text.
- The Rust text layout library among the references shows that visual motion needs glyph levels and an affinity at direction boundaries. That confirms R4's shape: geometry answers, the model stays logical.
- Per-block direction detected from text and applied at draw time is what the references do; none store it by default.
- Asynchronous decorations from a checker, recomputed for changed ranges only, are the model for spell-check.

## Order of work

1. M1: roles, names and states on rows (A11-01 to A11-05); names on our controls (A11-06). Assert them in view tests through the framework's test tree.
2. M2: the missing keys (A11-09), focus order and marks (A11-12, A11-13), announcements (A11-07, A11-08), the string table (A11-28).
3. M2: verify right-to-left layout and scripts by hand with a fixture (A11-16, A11-20, A11-21); file what fails with the component library.
4. M3: reduced motion and contrast (A11-24, A11-26); text scaling check (A11-27).
5. M5: spell-check decoration source (A11-22) with the change feed.
6. M6: R6 and R4 land; exposed text (A11-14, A11-15), visual motion and mirrored rows (A11-17, A11-18); the screen-reader pass (A11-30).

## Open questions

- Is the editor's role a multi-line text field or a document with children? The first reads better in composers, the second in pages; it may follow the preset.
- How does a screen reader user reach rows outside the viewport, given only visible rows exist as elements? The table of contents and find are the proposed ways; is that enough?
- Should direction be a tune from the start so a person can override detection?
- Which ratio do we hold highlights to, given six named colors in two themes?
- Does the host or the component library own the announcer?
