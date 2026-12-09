# Status

Newest first.

## 2026-12-09: anchors as bytes

- `Anchor::encode` writes an anchor as versioned bytes, and `Store::decode_anchor` reads them on any replica, so a caret or a selection end can travel as presence (BUG-13, #163). Version 1 holds the block ID, the affinity, the offset and the replicated text's position marker, not the block's text: the receiving store takes that, and the block after it, from its own document, and the anchor follows edits and splits from there. Damaged bytes, an unknown version, extra bytes, a block the receiver lacks or a marker from another block give `None`. The specification (B5) gives the layout.
- Tests: `editor-store/tests/anchor_bytes.rs`: round trips at every grapheme boundary with both affinities, empty text, two replicas editing around a sent anchor, a split after it arrived, and every truncation, flipped byte and seeded random damage.

## 2026-12-09: the change summary names the text that changed

- `Changes::text` lists, for each changed block whose text differs, one span of its new text that covers everything that changed; the text before and after it is as it was, its ends are grapheme boundaries, and an empty span is where text was only taken out (BUG-17, #162). The store fills it for transactions, undo, redo and merges from other replicas, by trimming what the text before and after share at each end. Added and removed blocks have no span. The `isonomic-editor` crate does not expose it yet. The specification (B5) now says what the span means.
- Tests: `editor-store/tests/text_spans.rs`, and unit tests of the trimming in `editor-store/src/store/spans.rs`.

## 2026-12-09: offsets inside a grapheme are refused

- `ReplaceText`, `AddMark` and `RemoveMark` with a range end inside a grapheme cluster are refused with `ModelError::BadRange` and leave the document as it was, and `Store::anchor` returns `None` there, as the specification says (#48). An offset inside a UTF-8 character already was.
- Commands still take a selection that ends inside a grapheme, as an input method can name one: typing, deleting and Enter widen their operation to the graphemes the selection touches and put the parts outside the selection back with their marks and atoms, so the text comes out as before. Enter with the caret inside a grapheme (typed text joined the one after it) splits after that grapheme. The view anchors marked text, and a selection end inside a grapheme, at the start of that grapheme.
- Tests: `editor-store/tests/mid_grapheme.rs` is no longer ignored; new `editor-blocks/tests/grapheme_ranges.rs`; `editor-blocks/tests/joining.rs` takes the caret's anchor at the start of its grapheme.

## 2026-12-09: fixture replay for Markdown, paste, input rules and HTML export

- `corpus/fixtures/` holds 157 small cases with the output each is expected to give, replayed by `crates/editor-blocks/tests/fixtures.rs`, one test per area: the Markdown reader (49 cases, compared as the block tree), the Markdown writer (28, which must also read back to the same tree), HTML export (21), paste of Markdown and plain text (24, the tree and selection after it) and input rules (35, typed keys including Enter, Backspace, Tab, undo and redo). The cases cover each block type and mark, escapes, unpaired delimiters, links and their schemes, fences, list nesting and limits, CRLF line ends, mixed scripts, emoji sequences, combining marks, bidirectional and control characters.
- `UPDATE_GOLDEN=1` writes the expected outputs anew. A case that shows an open defect is listed in its folder's `known.txt` with the issue and keeps the correct output, written by hand; it fails once it matches. Eleven cases are listed now: HTML export (#43, #46, #154, #159), the Markdown reader (#152, #153, #156, #157) and the Markdown writer (#155, #158). `docs/spec/integration.md` (B12) now names the fixtures as the Markdown mapping and lists the losses that are intended. The format is in `corpus/fixtures/README.md` and `docs/spec/integration.md` (B17).

## 2026-12-09: find matches a word-final sigma in any case

- `find_text` takes the word-final sigma (`ς`) as the ordinary one (`σ`) on both sides, so a search for `οδος` finds `ΟΔΟΣ` and the other way round; a capital sigma lowers to `σ` one character at a time, which missed every word-final one (#53). The test in `editor-blocks/tests/find_replace.rs` is no longer ignored.

## 2026-12-09: rich text from runs with a huge length

- `InlineText::from_runs` refuses runs whose lengths add up past the largest offset with `ModelError::BadRuns`, on every build. A debug build used to panic on them, and a release build could accept runs that no longer cover the text (#57). The test in `editor-model/tests/inline_offsets.rs` is no longer ignored.

## 2026-12-09: recording a change takes constant work (BUG-19, #135)

- Recording an undo step no longer adds up the commits of the whole history (up to 100,000) to know whether to trim it: the store keeps the count as steps are recorded, joined, undone, redone and trimmed, and drops the oldest step from the front of a `VecDeque`. What the history keeps is unchanged. New unit tests in `editor-store/src/store/tests.rs`.

## 2026-12-09: a local edit that makes room brings in a left-out block (#127)

- When blocks are left out for the limit on blocks or depth, a local transaction that removes or moves blocks reads the document again, so a block that now fits comes in at once and is reported as added with what the transaction changed. The snapshot is what a fresh load of the same bytes shows; it used to stay without the block until the next remote change. Other local edits, and every edit to a document with nothing left out, read nothing again. The specification (B19, blocks and depth) now says a left-out block comes in as soon as there is room. New tests in `editor-store/tests/left_out.rs`.

## 2026-12-09: saved bytes open under given limits (BUG-11, #133)

- `Store::open_with_limits` opens saved bytes under the limits it is given, so a store whose limits are raised or lowered opens its own bytes as it saved them: blocks past the limits are left out and edits are held to them. `Store::open` keeps the default limits. The scale example opens its second replica under the raised block limit it builds with, so at 100,000 blocks nothing is left out. New tests in `editor-store/tests/open_limits.rs`.

## 2026-12-09: release candidate 1.0.0-rc.3

- Version 1.0.0-rc.3, tagged `v1.0.0-rc.3` on its merge commit. Since 1.0.0-rc.2: remote edits to blocks left out for a limit no longer read the whole document, a block another replica takes past a limit is held as that replica holds it, deep pastes are lifted instead of dropped, copying a block with its child works, over-long imported paragraphs are cut instead of dropped, and the Markdown reader and writer keep marks, empty blocks, leading markers and fenced blocks as written and read in about linear time. `CHANGELOG.md` lists the changes; `docs/integration.md` and `docs/api.md` now speak of 1.0.0-rc.3.

## 2026-12-09: known issues after the Markdown fixes

- The known issues of `docs/integration.md` drop the Markdown reader issues fixed today (#67, #68, #70, #71) and name the one still open (#128: a mark that starts or ends on a space reads back as literal delimiters).

## 2026-12-09: Markdown blocks after a tagged fence with its own ID

- The Markdown reader no longer drops a block when the ID source produces an ID that a block read from a tagged fence already has: every ID the reader draws is checked against the document and a taken one is skipped, so the block gets the next free ID. The same holds for a child in a fence that repeats its parent's ID (#67). IDs stay unique and none is given twice. New test in `editor-blocks/tests/formats.rs`.

## 2026-12-09: tagged fences that hold no readable block are kept

- A fenced block tagged `isonomic:` whose body is not a readable block (not JSON, or JSON where a block has no valid `id` or `type`, at any depth) is now read as a code block with the same info string and body, so its text stays in the document and is written out again as it was. It used to be dropped without a trace (#70). A tagged block that cannot be added to the document (past a limit) is kept the same way. New test in `editor-blocks/tests/formats.rs`.

## 2026-12-09: Markdown code lines indented less than their fence

- The Markdown reader removes only whitespace from the start of a line inside an indented fence: up to the fence's indent, less when the line has less. It used to cut as many bytes as the fence was indented, so a line indented less than the fence lost its first characters (#68). New test in `editor-blocks/tests/formats.rs`.

## 2026-12-09: Markdown reading in about linear time

- The Markdown reader no longer takes time growing with the square of a paragraph's length when it holds many delimiters with no partner (`[`, `<u>`, a link with no closing parenthesis and the others) (#71). Each paragraph searches for each kind of closer once: a kind with no closer after some point is not searched for again, and a closer found further on is used until reading passes it. A 100 KB paragraph of `[ ` took 0.9 s in a release build and now takes about 3 ms. A paragraph with many short marked spans (`*a*b` repeated) already reads in one pass, about 5 ms for 40 KB; such a paragraph is past the limit on runs and is still left out, which is a separate issue.
- Whether a delimiter is a closer no longer depends on where the search for it started: one preceded by an odd run of backslashes is skipped and the next one is tried, also when the two overlap. So bold text `*`, written `**\***`, reads back as bold; it used to come back as literal asterisks.
- New tests: unit tests in `editor-formats` that count the bytes searched for closers (at most four times the input, on fixed inputs), and `scale::markdown_with_delimiters_that_have_no_partner` (900 KB paragraphs).

## 2026-12-09: tests for the Markdown reader

- `crates/editor-blocks/tests/markdown_reader.rs` covers the Markdown reader: unclosed, nested, indented and tagged code fences, fences ending paragraphs, quotes and lists, list depth and ragged indents, lines that only look like list items, unpaired delimiters and escapes, marks on non-ASCII text, link addresses, quotes, heading levels, line endings, the text and block limits, and seeded generated input that always reads back.

## 2026-12-09: tests for the canonical JSON reader on hostile input

- `crates/editor-formats/tests/json.rs` and `crates/editor-formats/tests/json_inline.rs` cover the canonical JSON reader on malformed, repeated and over-limit input: what is not a document is refused, repeated keys take the last value, repeated IDs and blocks past a limit are left out with what is under them, malformed marks and atoms degrade, and what is read always writes and reads back the same.
- A known defect is two tests marked ignored: a deeply nested property, or a document under a raised depth limit, is written but not read back (#45).

## 2026-12-09: tests for byte offsets over wide text

- `crates/editor-model/tests/inline_offsets.rs`, `crates/editor-store/tests/offsets.rs` and `crates/editor-store/tests/remote_text.rs` cover byte offsets over emoji sequences, combining marks, CJK and atoms: grapheme boundaries, inserts, deletes and marks at every boundary, anchors, undo, and text edited by another replica.
- Two known defects are tests marked ignored: offsets inside a grapheme cluster are accepted (#48, `crates/editor-store/tests/mid_grapheme.rs`, since fixed), and a run length that overflows makes `InlineText::from_runs` panic (#57).

- Two known defects are tests marked ignored: offsets inside a grapheme cluster are accepted (#48, `crates/editor-store/tests/mid_grapheme.rs`), and a run length that overflows makes `InlineText::from_runs` panic (#57, since fixed).

## 2026-12-09: tests for the input rules at their edges

- `crates/editor-blocks/tests/input_rules.rs` covers the input rules at their edges: every trigger and its near misses, a prefix typed before existing text or away from the start, rules only in paragraphs (also inside a quote), list items changing kind with their children, undo and redo of a rule, divider and code rules, rules past the limits, and rules fired on two replicas at once.
- `crates/editor-gpui/tests/presets.rs` checks that a compact editor fires only the rules of the block types it offers, and a document editor fires them all.

## 2026-12-09: tests for find and replace at their edges

- `crates/editor-blocks/tests/find_replace.rs` covers find and replace at their edges: matches at block edges that never overlap, case ignored in every script, document order through nesting and every kind of text, marks across and inside a match, multi-byte replacements, the caret after replace-all, ranges inside a character or from an older document, a replacement over the text limit, convergence on two replicas, and replace-all as one undo step.
- A known defect is a test marked ignored: a word-final sigma is not found when the case differs (#53, since fixed).

## 2026-12-09: tests for damaged, stale and out-of-order remote bytes

- `crates/editor-store/tests/remote_bytes.rs` covers bytes from other replicas: every truncation and flipped byte of a snapshot or an update is refused or read as a valid document and leaves the receiver as it was, bad and stale version markers, an update that arrives before the one it builds on, the same bytes twice, IDs kept clear of the ones in opened bytes, structure past a limit left out, and repairs after an import kept out of the undo history.
- `crates/editor-store/tests/raw_documents.rs` covers well-formed bytes that are not a valid document: malformed blocks skipped with their children, text with unexpected attributes and characters, and a document with no block tree.

## 2026-12-09: tests for the HTML export

- `crates/editor-blocks/tests/html_export.rs` covers the HTML export: text escaped once in every block type and under marks, link targets that cannot leave their attribute and unsafe schemes dropped with their text kept, marks nesting and closing in order, atoms, heading levels and to-do states of every shape, lists opening and closing where their kind changes and nesting to the depth limit, blocks with no form of their own, repeatable export, and large documents.
- Three known defects are tests marked ignored: a heading level below 1 written as `<h3>` (#43), an atom's label not written (#46), and child blocks written inside `<p>` (#47).

## 2026-12-09: an over-long imported paragraph is cut, not dropped (BUG-10, #92)

- `from_markdown` and `from_plain_text` cut a block's text that is past the text limit to the limit, on a grapheme boundary, and keep the block; it used to be left out without a trace. The specification (B19) said such an import is refused and now says it is cut. The caller is not told that a block was cut. New test `integration::formats::an_over_long_paragraph_is_cut_on_a_grapheme_boundary`; `an_over_long_paragraph_is_truncated_not_dropped` is no longer ignored.

## 2026-12-09: nested and adjacent bold and italic survive Markdown (#59)

- `to_markdown` keeps a mark open across neighbouring runs that share it, so each marked stretch is written as one pair of delimiters and the pairs nest (`**a *b* c**`), instead of closing and reopening every mark at each run. Italic is written as `_` where its `*` would touch the `**` of bold (`**_a_**`, `_a_**b**`), and as `*` elsewhere, so the writer never writes three or more asterisks in a row. The reader is unchanged; the golden files do not change. New tests in `editor-blocks/tests/markdown_emphasis.rs`: the issue's cases, and every combination of bold, italic, strike, underline, highlight and links on three runs (in two sets of four marks) read back with the same text and marks.

## 2026-12-09: empty headings and list items survive Markdown (#63, #64)

- `from_markdown` takes a line of one or more `#` with nothing after them as an empty heading of that level, and a list marker with nothing after it (`-`, `*`, `+`, `1.`, `- [ ]`, `- [x]`) as an empty item of its type. The writer writes an empty heading as `## ` and an empty item as `- `, and trims the trailing space at the end of the document, so these used to read back as paragraphs `##` or `-`, or, for a to-do, a bulleted item `[ ]`. A `#` or marker followed by text with no space (`#tag`, `-1`) is still text. A line holding only a marker now ends a paragraph above it rather than continuing it. The golden files do not change. New tests in `editor-blocks/tests/markdown_empty.rs`.

## 2026-12-09: Markdown escapes a block marker at the start of a paragraph (#61)

- `to_markdown` escapes a `-`, `+`, `#` or `>` at the start of each line of a paragraph (after any leading spaces) and the `.` after leading digits, so a paragraph whose text starts with `- `, `1. `, `# `, `> ` or is `---` reads back as the same paragraph. The reader already turned these escapes back into the plain character. Other text is written as before; the golden files do not change. New tests in `editor-blocks/tests/markdown_markers.rs`; two view tests that type `> ` and `# ` into a paragraph now expect the marker escaped.

## 2026-12-09: remote text past the local limit is held as the replica holds it (BUG-08, #50)

- A remote edit that takes a block's text, marks or properties past a limit of this replica is taken in as the replica holds it, as the specification (B19) now says: the snapshot and the replica, and every replica that holds the block, show the same text, so offsets mean the same everywhere. `Document::over_limit` names the limit; an edit made here that would grow the block is refused; past the ceiling of four times the limit the block is left out until another replica cuts it down. This was built with the store-correctness change below; the stress test that asked for the text to be cut to the local limit now checks this behaviour and is no longer ignored. Cutting the text instead would leave this replica's text different from the others' and every later offset wrong.
- `stress::limits::remote_text_past_the_local_limit` checks the block is held whole, flagged and equal on both replicas, refuses to grow here, is left out past the ceiling and comes back once cut down.

## 2026-12-09: remote edits to blocks left out for the block or depth limit

- An edit from another replica to a block this replica leaves out for the limit on blocks or on depth, or to a block under one that is left out, changes nothing here and no longer re-reads the whole document (BUG-07, #90): ten remote keystrokes in such a block cost no full read instead of ten. The last full read remembers which blocks it left out whatever they hold. Once a block is removed, added or moved here while blocks are left out, one of them may fit again, so the next remote edit to it reads the document again and brings it in. A change to the tree from another replica while blocks are left out still reads the whole document, as before.
- A block inserted here after a block that is left out lands where it was put, in the replica as in the snapshot (#51; the store already placed it so, and now has the reported case as a test).
- New tests: `editor-store/tests/left_out.rs` (edits past the depth limit, a left-out block coming in once there is room, an insert after a left-out block). `integration::remote::remote_edits_past_the_block_limit_do_not_re_read_everything` is no longer ignored.

## 2026-12-09: nested pastes past the depth limit are lifted (BUG-15, #94)

- `editor_commands::insert_fragment` and `duplicate_blocks` put a pasted block that would go past the depth limit at the deepest level allowed, after the blocks already pasted there, so the paste keeps its order and drops nothing. The whole paste used to be dropped. The specification (B19) said only that a block past the depth limit is left out; it now says that holds for load and remote update, and that a paste lifts such blocks instead.
- Tests: `integration::paste::pasting_nested_blocks_near_the_depth_limit` (un-ignored, and now checks every block went in and none passes the limit) and `integration::paste::pasting_nested_blocks_at_the_depth_limit`.

## 2026-12-09: copying a block with its child selected (BUG-14, #93)

- `editor_commands::copy_fragment` drops a selected block whose ancestor is selected too, as other block commands do, so copying or duplicating a selection that names a block and one of its children copies the block once, with the child under it. It used to give nothing.
- Un-ignored test: `integration::paste::copying_a_parent_and_its_child`, which now also checks the copy's shape.

Earlier entries: [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-04.md`](status-2026-12-04.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).
