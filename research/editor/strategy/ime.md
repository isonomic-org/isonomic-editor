# Strategy: IME and text input

## What it is

Everything the platform's text services do to the document: input methods that compose text before committing it (Japanese, Chinese, Korean and others), dead keys, the press-and-hold accent menu, the system emoji picker, dictation, and services that replace a range. Features: [features/ime.md](../features/ime.md).

## Where we stand

The contract is implemented and tested in a headless window with synthetic calls: commit, mark, update, UTF-16 conversion, one undo step per composition (IME-01, IME-02, IME-07 to IME-10). Nothing has been run with a real input method, so most rows are partial. Three things are known gaps: marked text is not drawn as marked (IME-14), input rules can fire on marked text (IME-15), and the box reported for the candidate window is one pixel wide at the range's start (IME-12). A composition under remote edits (IME-17), reconversion (IME-22) and the manual script (IME-26) are missing.

## Design

1. **The view implements the UI framework's input handler; nothing else talks to the platform.** The handler is registered at paint for the focused editor. Reason: rule 4 and B10; the framework already carries macOS, Linux and Windows input methods.
2. **Marked text is real text in the document.** Each update replaces the marked range through `Store::apply` like any typing. Reason: rule 5 (one way to change a document), and layout, wrapping and the caret are then correct with no second text path. The cost is that marked text reaches other replicas; see point 9.
3. **A composition is one undo step, by construction.** `Store::join_next(true)` is set while a marked range exists, so each update joins the step the first one opened; the commit closes it. An undo during composition is refused until commit. Reason: B5 and B22; to the person typing, a composed word is one edit.
4. **UTF-16 exists only in `units.rs` and `input.rs`.** The platform's ranges are converted to bytes on entry and back on exit, clamped to the text and to cluster boundaries. Reason: rule 7.
5. **The platform's document is the block that holds the caret.** All ranges are relative to that block's text. Reason: B10 confines composition to one leaf; input methods ask for a few characters of context, never for the document, and a small "document" keeps every conversion proportional to one block.
6. **If the caret leaves the block, the composition is committed as it stands.** A click elsewhere, a programmatic selection or a remote change that moves the head ends it: the marked state is cleared and the text stays. Reason: marked text in a block that no longer has the caret cannot be updated by the platform.
7. **While a marked range exists, the editor does not interpret what is typed.** No input rule, no typeahead trigger, no automatic link, no typography. After the commit, the committed text is checked once. Reason: a half-composed word can look like a rule prefix; the reference editors all guard this. This is the fix for IME-15: `EditorState::insert_text` takes "composing" into account, with a test.
8. **Keys belong to the input method while it is composing.** Enter, arrows, Escape, Tab and Backspace are offered to it first by the framework. Editor shortcuts with Command do nothing until commit. Reason: Enter must commit, not split.
9. **Other replicas see marked text as ordinary text; presence marks it.** We do not hold marked text back from sync. A remote caret decoration can show "composing" later. Reason: holding it back needs a second text path (against point 2) and a merge on commit.
10. **The marked range becomes a pair of anchors.** With SEL-24, `composing` is `(BlockId, Anchor, Anchor)`, so a remote insert before it moves it. If either anchor's text is deleted remotely, the composition is cancelled and the platform is told to unmark. Reason: IME-17.
11. **Marked text is drawn with decorations, not marks.** A dotted or thin underline over the marked range and a thicker one over the input method's inner selection, as ephemeral ranges (B9). Reason: it never enters the document as formatting, and R2 already gives the underline styles.
12. **The candidate window gets the real rectangle of the asked range.** `bounds_for_range` returns the union of the range's boxes on its first drawn line, in window coordinates, from leaf geometry. Reason: input methods place the candidate list under the clause, and a one-pixel box at the wrong line puts it over the text.
13. **Marked text takes the marks at the caret, including pending marks, and keeps them on commit.** Reason: turning bold on and then composing must give bold text.
14. **Read-only registers no input handler.** Reason: an input method should not open over text it cannot change.
15. **Verification is by hand, on a script, at every milestone.** Headless tests can only replay calls; they cannot prove an input method works. The script is [qa/ime.md](../qa/ime.md), run on the Intel Mac first. Reason: B22.

## What we take from the references

See [references/ime.md](../references/ime.md).

- The native editor built on the same UI framework keeps marked ranges as anchor ranges with their own highlight and clears them on unmark. We take the anchors (point 10) and the highlight (point 11), with one range instead of one per selection.
- The framework's own example text field is the smallest correct implementation of the contract; our `input.rs` should be diffed against it once, method by method, especially `bounds_for_range`.
- The web editors spend most of their input code undoing what the platform did to their rendering. We have no such problem: the platform never edits our text directly. What carries over is their list of guards: no rules, no typeahead, no redraw of the composing node's identity, no sync rewrite of it.
- The web collaboration bindings defer applying remote changes to a composing node. We cannot defer an import, so we use anchors and cancel only when the marked text itself is deleted.
- One reference keeps a page of manual input cases and a page that logs input events. We adopt both ideas: the script, and a debug log of handler calls in the playground to attach to defect reports.
- A voice control integration in the references shows that "replace a range that is not the selection" must work; our `replace` takes an explicit range already.

## Order of work

1. M1: guard rules and triggers during composition (IME-15) with a view test.
2. M1: run the script on the Intel Mac with the system Japanese, Chinese (pinyin) and Korean (2-set) input methods; fix what it finds; record in `docs/status.md`. This closes the M1 exit criterion.
3. M1: draw marked text (IME-14) and report real bounds (IME-12).
4. M2: commit on caret leaving the block (point 6); refuse undo during composition; no handler in read-only (IME-23).
5. M2: run the script on Apple Silicon and on Linux with both backends (IME-25).
6. M5: anchors for the marked range (IME-17) with SEL-24.
7. M6: decide reconversion (IME-22).

## Open questions

- Does the UI framework tell the view when the platform cancels a composition from outside (a click on another window)? If not, we need a request to the component library.
- Should an undo pressed during composition cancel the composition instead of being refused?
- Is reconversion in scope? It needs the platform to be able to mark committed text again, which our contract allows through `replace_and_mark_text_in_range` with a range.
- With several input sources (keyboard plus dictation) active, can two marked ranges exist? We assume one.
