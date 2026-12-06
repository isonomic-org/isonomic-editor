# Strategy: Clipboard and paste

## What it is

Copy, cut and paste between this editor and itself, between two documents, and between this editor and other apps. It covers what is written to the clipboard, the order in which flavors are read back, how a pasted fragment is fitted into the document, and what limits and presets do to it.

## Where we stand

Inside the editor the loop is closed: Markdown as the text, the typed payload attached to it, fresh IDs on paste, plain paste, the paste limit, the Compact restriction (CLP-01 to CLP-20). What is missing falls in three groups: fitting a multi-block paste into the middle of a block (CLP-21, CLP-22), links (CLP-23, CLP-24), and everything that needs a richer clipboard or `Host` (CLP-25 to CLP-29). Rows marked partial are built and wait for a check by hand on macOS.

## Design

1. **A copy is a fragment, and a fragment is a document.** `copy_fragment` returns a `Document` of its own. Every format already reads and writes documents, so no second serializer exists for clipboard content, and limits apply to a fragment the same way they apply to a file.
2. **Three flavors, most exact first.** Paste reads the typed payload (canonical JSON), then HTML through the allow-list, then text read as Markdown. Copy writes all three. Until R5 lands the payload rides in the text entry's metadata and there is no HTML; the order of reading does not change when R5 lands, only the carriers do.
3. **The payload is trusted no more than a file.** It is read by `from_json` with the document's registry and limits. Unknown block types are kept, repeated IDs and blocks over a limit are skipped, and a payload that does not parse falls back to the text. Reason: the clipboard can hold anything another process wrote.
4. **IDs are given at insertion, never repaired later.** `place_copies` draws fresh IDs from the store's ID source for every pasted block, including a cut pasted back. Rule 2 (IDs never reused) then needs no duplicate scan, and two peers pasting the same payload cannot collide.
5. **Paste is one pure command and one transaction.** `insert_fragment(doc, selection, fragment, ids)` deletes the selection, inserts, and returns the caret. It goes through `Store::apply` with `Intent::Paste`, so it is one undo step and one change summary.
6. **Fitting rules, to build (CLP-21).** A fragment has an open start when its first block is rich text and an open end when its last is. An open start joins the text before the caret; an open end takes the text after the caret. Blocks between go in as siblings after the block the caret is in. A fragment whose first block has no text (a divider) splits the current block and goes between the halves. The current rule (one childless text block is text, anything else goes after) stays as the case where both ends are the same block.
7. **Code blocks take text.** Pasting into plain content inserts the fragment's plain text with its new lines, in every case, and no block is created. This is the one place where the target's content kind overrides the fragment's shape.
8. **Presets filter before insertion, not after.** `restrict_fragment` runs on the fragment, so the transaction that reaches the store is already legal for the preset and undo never shows a state the preset forbids. ReadOnly answers copy only.
9. **Paste rules are data.** A small ordered list of rules runs on a fragment before insertion: a single web address over a selection becomes a link on that selection (CLP-23); a bare address becomes linked text. Each rule is a pure function from (fragment, selection) to a transaction or nothing. They register like input rules (B6).
10. **Files and images never touch the editor's own storage.** A pasted image or file inserts a placeholder block in one transaction and hands the bytes to `Host::store_file`. When the host answers, a second transaction sets the block's props. If the host has no such capability the placeholder stays and says so. The headless crates see only the props.
11. **HTML in is an allow-list, HTML out is `to_html`.** The reader maps a fixed table of elements to block types and marks, reads text from everything else, drops scripts, styles and event attributes, and allows links only for the allowed schemes. It is a headless parser in `editor-formats` with a fuzz target.
12. **Refusals are reported.** A paste over the limit, or cut down by a limit or a preset, emits an editor event the host can show. The document is still never left invalid.

## What we take from the references

See [references/clipboard-and-paste.md](../references/clipboard-and-paste.md).

- The reference editors that feel best on paste all model a pasted fragment with open ends and fit it, rather than choosing between "text" and "blocks". Decision 6 adopts that, in a simpler form that suits a tree with no list containers.
- All of them write their own exact flavor beside HTML and text and prefer it on paste. We already do.
- One block editor repairs duplicate IDs after paste with a scan on every transaction, and needs special care under collaboration. Giving IDs at insertion avoids the whole class.
- Paste rules as a registry separate from input rules is the cleanest way to add link pasting without touching the core command.
- The file handling that works is placeholder first, host upload second, props last.
- A code editor built on the same UI framework attaches metadata to the text entry exactly as we do, which says the interim carrier is sound.

## Order of work

1. Check the typed payload, plain paste and the Compact restriction by hand on macOS (M2). Close the partial rows.
2. Open-ended fitting for multi-block pastes, and the code block rule (M2).
3. Paste rules: address over a selection, bare address (M2).
4. A refused or reduced paste event (M2).
5. HTML reader with its allow-list and fuzz target, headless, ahead of R5 (M3). Wire to the clipboard when R5 lands.
6. Images and files through `Host` (M3, with the image and file blocks).
7. Cell ranges in tables (M3).

## Open questions

- Should text on the clipboard that is not Markdown-looking be parsed as Markdown at all? Today it always is. One reference detects first. A wrong guess either way is visible to the user.
- When a paste is cut down by a limit, do we paste the part that fits or refuse the whole? The spec says degrade; the paste limit refuses. To decide per limit.
- Does a cut followed by a paste in the same document keep the original IDs (a move) or give fresh ones? Today fresh. Comments and links to blocks would follow a move.
- The payload carries IDs of the source blocks. Do we want them stripped for privacy when the clipboard leaves the app?
