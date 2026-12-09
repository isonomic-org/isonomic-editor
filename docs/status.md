# Status

Newest first.

## 2026-12-09: Markdown code spans with backticks

- The Markdown writer writes code-marked text that holds backticks between a run of backticks longer than any inside it, ``` ``a`b`` ```, with a space inside each end when the text starts or ends with a backtick, or starts and ends with a space (#158). It used to turn each backtick into `'`. Adjacent code runs that differ only in marks Markdown has no form for are written as one span.
- The reader ends a code span at the next run of exactly as many backticks and takes one space off each end of a span that starts and ends with a space and is not all spaces. A run of backticks with no partner, such as an empty pair, stays as text (#149); it used to disappear. Runs of backticks are found in one pass over the text, so reading stays about linear.
- A line that starts with three or more backticks opens a fenced block only when no backtick follows in its info string; otherwise it is a paragraph that starts with a code span.
- New tests in `editor-blocks/tests/markdown_code.rs`, among them a seeded round trip over code text made of backticks, spaces, backslashes and delimiters between other text; a unit test that runs of backticks without a partner are searched for once; new fixture cases `markdown-in/code-span-backtick-runs` and `markdown-in/code-span-at-line-start`; the known case for #158 runs.

## 2026-12-09: Markdown link addresses

- The Markdown reader keeps a link address as it is written: `%29` is no longer turned into `)` (#152). A backslash before ASCII punctuation in an address is an escape, and an address may be written in angle brackets, `[a](<https://example.com/a b>)`, where it may hold spaces and parentheses.
- The writer writes an address that holds whitespace, a parenthesis, an angle bracket or a backslash in angle brackets, with `<`, `>` and `\` in it escaped (#155); any other address is written as it is. Before, a `)` was written as `%29`, which read back as `)` but changed an address that held `%29`. The case `markdown-out/link-with-parentheses` changes to `[wiki](<https://example.com/a_(b)>)`.
- `markdown_reader::a_link_address_keeps_a_closing_parenthesis` now reads the angle-bracket and escaped forms. New tests in `editor-blocks/tests/markdown_links.rs`, among them a seeded round trip over addresses made of spaces, tabs, parentheses, angle brackets, backslashes, brackets and percent escapes; new fixture cases `markdown-in/link-address-forms` and `markdown-out/link-with-brackets-and-backslash`.

## 2026-12-09: paste into a code block as written

- Text pasted into a code block goes in as it is written, line breaks included (#151): no Markdown is read, so `**x**` stays `**x**`, and no blocks are made. The same goes for paste as plain text, whose lines used to become paragraphs after the code block. A typed payload copied from the editor is still read first. Line ends are made `\n`; text past the paste limit is refused.
- `editor-commands` adds `pastes_as_written` (the selection starts in a block that holds plain text) and `paste_as_written`, which the view and the paste fixtures use.
- New fixture cases `paste/into-a-code-block` and `paste/plain-over-a-range-from-a-code-block`, and a view test in `editor-gpui/tests/clipboard.rs`. `editor-blocks/tests/paste_as_written_limits.rs` checks that a paste past the paste limit is refused and one that would take the block past its text limit changes nothing.

## 2026-12-09: HTML export: line breaks and link schemes

- HTML export writes a line break inside a block's text as `<br>` (#154): a quote, paragraph, heading or list item on two lines used to show as one line in a browser. Code blocks keep their newlines inside `<pre>`.
- A link's scheme is matched without regard to case (#159): `HTTPS://`, `Http://` and `MAILTO:` are written as links, with the address as it is; other schemes are still written as text.
- The golden `corpus/tour.html` now shows its two-line quote with `<br>`. The known cases `html-out/quote-lines` and `html-out/link-schemes` run; new case `html-out/line-breaks-in-blocks` and two tests in `editor-blocks/tests/html_export.rs`.

## 2026-12-09: inline Markdown reader in its own file

- The reader of inline Markdown (marks, links and code spans inside a block's text) moves from `editor-formats/src/markdown_in.rs` to `markdown_inline.rs`, unchanged, so that fixes to it keep both files under the size limit.

## 2026-12-09: empty paragraphs through Markdown

- The Markdown writer writes an empty paragraph, or one with only spaces and tabs, as a line `&nbsp;`, which most Markdown readers show as an empty line; the reader reads that line, on its own, as an empty paragraph (#145). An empty paragraph between, before or after other blocks now survives writing and reading back. A paragraph whose line is that text is written escaped (`\&nbsp;`) and reads back as text.
- The empty paragraph a document ends with as its only block, or after a block with no text such as a divider, is not written, since normalization puts it back on reading; so a blank document is still written as an empty line. An empty paragraph after text at the end is written as `&nbsp;`.
- New tests in `editor-blocks/tests/markdown_empty.rs` and the fixture case `markdown-out/empty-paragraphs`. The specification (B12) gives the form.

## 2026-12-09: Markdown line starts: indent is ASCII whitespace, and a heading needs a space

- The Markdown reader takes only spaces and tabs as a line's indent. A non-breaking space, or any other space, at the start of a line is text, so a `#`, `>`, fence or divider after it is text too, as a list marker after it already was (#150). Such a paragraph keeps its leading space through writing and reading back.
- A line that starts with `#` but is not a heading (`#Tag`, `##` and a tab) continues the paragraph above it instead of ending it (#153). Only a `#` run followed by a space or by nothing is a heading, as for the input rules.
- New tests in `editor-blocks/tests/markdown_line_start.rs` and the fixture case `markdown-in/non-breaking-space-before-a-marker`; the case `heading-needs-a-space` runs again. The specification (B12) says which whitespace is indent: spaces and tabs, except that a list marker is read only after spaces.

## 2026-12-09: Markdown dividers in every form, where they were written

- The Markdown reader takes a line of three or more `-`, `*` or `_`, all the same character, with spaces or nothing between them, as a divider: `----`, `****`, `- - -` and `* * *` read as one divider each, as `---`, `***` and `___` did (#156). A divider line right after a paragraph line ends the paragraph, so the divider comes after it instead of before it (#144).
- The writer escapes the first dash of a bulleted item whose line would read as a divider (an item with the text `- -` is written `- \- -`), so it reads back as the same item. When the text starts with a space, the escape still goes on its first dash, so no backslash is left in the text read back. The line-start rules the reader and writer share moved into `editor-formats/src/markdown_lines.rs`.
- New tests in `editor-blocks/tests/markdown_dividers.rs` and the fixture case `markdown-in/divider-after-a-line`; the cases `divider-forms` and `marks-empty-pairs` run again.

## 2026-12-09: Markdown lists nested past the depth limit

- The Markdown reader no longer drops list items nested deeper than the depth limit (#157). Each goes in at the deepest level allowed, after the items already at that level, as a nested paste does: of 40 nested items under the default limit of 32, the 32nd to the 40th are siblings at depth 32. Pasting such a list keeps every item too.
- `editor-blocks/tests/markdown_reader.rs` checks the order and depth under the default limit and under limits of 1, 2 and 5; `editor-formats/tests/import_limits.rs` now expects the lifted item. The fixture case `markdown-in/list-deeper-than-the-limit` runs again, and `paste/list-deeper-than-the-limit` is new. The specification (B12) says so.

## 2026-12-09: release candidate 1.0.0-rc.4

- The `isonomic-editor` crate is at 1.0.0-rc.4, tagged `v1.0.0-rc.4`. The CHANGELOG section names what changed since 1.0.0-rc.3; `docs/integration.md` pins the new tag and keeps its list of what was fixed since 1.0.0-rc.3.

## 2026-12-09: a limit on how deep property values nest

- `Limits::value_depth` (64 by default) bounds how deep a property, tune or atom attribute value nests; `PropValue::depth` measures it without recursion (#45). An edit that would hold a deeper value (a new block, `SetProp`, `SetTune`, text with such an atom) is refused with `ModelError::Limit("value nesting")` and changes nothing.
- On load and remote update (`Document::adopt`, `refresh`, `set_text`) and on import (`Document::import`, used by the canonical JSON reader and for blocks carried in Markdown fences) only the value nested too deep is left out; the block, its text and its atoms stay, and `Document::over_limit` flags it. The ceiling is still measured on what the replica holds. The same bytes and limits always make the same document; a replica keeps the value and it comes in once another replica brings it within the limit. Markdown import names such blocks in `Imported::cut`.
- The canonical JSON reader now makes room for exactly the nesting a document written under its limits needs (two levels per block level, at most 128, plus four around a value nested as deep as `value_depth` allows, at most 128). A document of 128 block levels with values nested 64 deep in every block writes and reads back on a 2 MiB stack in a debug build. B19 in the spec gains the rule; the ignored test for #45 is replaced by tests in `editor-model/tests/nesting.rs`, `editor-formats/tests/nesting.rs` and `editor-store/tests/value_depth.rs`.

## 2026-12-09: anchors always resolve to a grapheme boundary

- `Store::resolve` moves an anchor back to the start of its grapheme when an edit joined the text around it into one, for instance a remote edit that removes the letter between another letter and its accent (#167). Before, the anchor kept pointing between the letter and the accent. This holds for the position an anchor reaches by following its text through a split too.
- `Store::decode_anchor` does the same for a position marker that now falls inside a grapheme of the receiver's text, instead of giving `None`. Without a marker, an offset off a grapheme boundary is still refused. The specification (B5) says so. The issue leaves the known-issues table of `docs/integration.md`.
- New tests in `editor-store/tests/anchor_graphemes.rs`: combining marks, joined emoji, flags and variation selectors for held and decoded anchors, and a seeded run of random edits on two replicas around anchors in which every resolved anchor is on a grapheme boundary.

## 2026-12-09: known issues after the fixes since 1.0.0-rc.3

- The known-issues table of `docs/integration.md` lists every open defect again: the two low ones left in the defect log (#134, #136), the anchor that can resolve inside a grapheme (#167), the Markdown, paste and HTML export defects the fixture cases found (#144 to #159), the rest of #45 and the platforms (#98).

## 2026-12-09: Markdown and plain-text import under the caller's limits

- `editor-formats` adds `from_markdown_with_limits` and `from_plain_text_with_limits` (BUG-18). They take `Limits` as `from_json` does: input longer than `paste_bytes` is refused with `FormatError::TooLarge`, the document is built and held to those limits, and the result, `Imported`, names the blocks whose text was cut to the text limit. `from_markdown` and `from_plain_text` are unchanged and keep the default limits.
- Paste of Markdown and of plain text in the view reads under the document's own limits instead of the defaults.
- New tests in `editor-formats/tests/import_limits.rs`.

## 2026-12-09: canonical JSON reading in about linear time, and deep documents

- Reading a block's rich text from canonical JSON builds its runs in one sweep over the sorted ends of its marks and atoms, instead of one whole-text edit per entry (#49). A later entry of a kind still wins over an earlier one and one that does not fit the text is still skipped; a unit test checks the result against applying the entries one by one on 2,000 seeded inputs. One paragraph with 40,000 marks (1.7 MB) took 38 s in a release build and now reads, and is left out for the limit on runs, in well under a second; 40,000 atoms the same. New scale test `scale::canonical_json_with_many_marks_or_atoms_on_one_block`.
- The reader no longer refuses a document the writer produced under a raised depth limit (#45, in part): it makes room for two levels of nesting per block level up to the depth limit (at most 128 block levels), plus 128 inside a block as before, and refuses anything deeper by a scan of the text before parsing, so hostile nesting cannot exhaust the stack. A property nested deeper than about 125 levels is still accepted by the model and refused by the reader; that half of #45 stays open, and its test stays ignored.

## 2026-12-09: Markdown marks that start or end on a space

- The Markdown writer no longer puts a bold, italic, strikethrough or underline delimiter next to whitespace on its inner side, where it would read back as a literal character (#128). Whitespace at the start of a marked stretch is written before its opening delimiters and whitespace at its end after its closing ones (`a **b**`, not `a** b**`); a pair with only whitespace inside is not written. That whitespace reads back without the mark; every other character keeps its text and marks. When marks start together, the one that lasts longest is opened outermost, so fewer stretches are closed and opened again.
- New tests in `editor-blocks/tests/markdown_spaces.rs`, among them a seeded round trip over random bold, italic, strikethrough, underline, link and highlight ranges on text with spaces: the text always reads back the same, no character other than whitespace loses or gains a mark, and no whitespace gains one; the same holds for a second round.

## 2026-12-09: HTML export of headings, atoms and nested blocks

- A heading whose level is below 1 is written as `<h1>`, as Markdown writes it as `#` (#43). An inline atom is written with its `label`, escaped, falling back to its kind, as in Markdown (#46).
- A block written as `<p>`, a heading or `<pre>` that has children is now written inside a `<div>` with its children after its own element, so no block sits inside a `<p>` and the nesting survives an HTML parser (#47). List items and quotes still hold their children directly. The ignored tests in `editor-blocks/tests/html_export.rs` run, with new ones for the `div` and an escaped label.

## 2026-12-09: release candidate 1.0.0-rc.3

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

Earlier entries: [`status-2026-12-09-rc3.md`](status-2026-12-09-rc3.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-04.md`](status-2026-12-04.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).
