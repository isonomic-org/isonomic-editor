# Changelog: 1.0.0-rc.4 and 1.0.0-rc.5

The earlier entries of [`CHANGELOG.md`](CHANGELOG.md), newest first.

## 1.0.0-rc.5, 2026-12-09

Fifth release candidate: Markdown keeps empty paragraphs, line breaks, dividers in every form, code spans with backticks, emphasis runs and link addresses through writing and reading; paste into a code block goes in as written; HTML export writes line breaks, and links whose `http`, `https` or `mailto` scheme is in any case; deeply nested values from other replicas are handled with bounded recursion.

### Fixed

- Deeply nested values from other replicas or loaded bytes are handled without unbounded recursion: a property, tune or atom attribute value is read at most 256 levels deep, and one nested deeper is left out with its block kept and flagged, as for any value past the nesting limit. A store holds `Limits::value_depth` to at most 255.
- The Markdown reader, and so Markdown paste, keeps list items nested past the depth limit: they go in at the deepest level allowed, after the items already there, instead of being dropped (#157).
- The Markdown reader reads `----`, `****`, `- - -` and `* * *` as dividers, as it read `---`, `***` and `___` (#156), and a divider line right after a paragraph line comes after that paragraph instead of before it (#144).
- The Markdown reader treats a non-breaking space at the start of a line as text, so a heading, quote, fence or divider marker after it is text, as a list marker already was (#150); a line that starts with `#` but is not a heading (`#Tag`) continues the paragraph above it (#153).
- Empty paragraphs survive Markdown: the writer writes one as a line `&nbsp;` and the reader reads that line as an empty paragraph (#145). An empty paragraph after text at the end of a document is written too; the one normalization puts back at the end (as the only block, or after a block with no text, such as a divider) is left out, since reading puts it back.
- HTML export writes a line break inside block text as `<br>` (#154), and writes a link whose scheme is `https`, `http` or `mailto` in any case as a link instead of text (#159).
- Text pasted into a code block, as Markdown or as plain text, goes in as it is written, line breaks included, instead of being read as Markdown or split into paragraphs (#151).
- A Markdown link address keeps `%29` as written instead of reading it as `)` (#152), and an address with a space, a parenthesis, an angle bracket or a backslash is written in angle brackets (`[a](<https://example.com/a b>)`), which reads back to the same address (#155). A link written by an earlier version whose address ends in a backslash now reads as text, since `\)` is an escape.
- Code-marked text that holds a backtick is written to Markdown between a longer run of backticks (``` ``a`b`` ```) and reads back the same, instead of the backtick turning into `'` (#158); a lone pair of backticks in Markdown stays as text instead of disappearing (#149).
- Markdown `**bold *both***` reads as bold text ending in bold italic instead of leaving a stray `*` (#147), and underscores inside a word (`snake_case_name`) stay as text instead of making part of it italic (#148). Italic next to bold inside a word is written so that it reads back the same.
- A line break inside a paragraph is written to Markdown as a backslash at the end of the line and reads back as a line break instead of a space; a line ending in two spaces reads as one too (#146).

## 1.0.0-rc.4, 2026-12-09

Fourth release candidate: defects in the store, the model, the formats and find that reach the embedding surface are fixed. Property values nest at most 64 levels, anchors always land on a grapheme boundary and travel to other replicas as bytes through the store, and Markdown and plain text can be read under the caller's limits.

### Added

- `Store::open_with_limits` in `editor-store` opens saved bytes under given limits; `Store::open` keeps the defaults (#133).
- Fixture replay tests: small input files with expected outputs under `corpus/fixtures/` for the Markdown reader and writer, paste, input rules and HTML export, updated with `UPDATE_GOLDEN=1`, with open defects listed by issue (#76).
- `Changes::text` in the store's change summary: for each block whose text changed, one span of its new text that covers the change, for transactions, undo, redo and merges (#162). Not exposed by the `isonomic-editor` crate yet.
- `Anchor::encode` and `Store::decode_anchor`: a versioned byte form of an anchor, so carets and selection ends can be sent to another replica and resolved there (#163).
- `editor_formats::from_markdown_with_limits` and `from_plain_text_with_limits` read under the caller's `Limits`, refuse input past `paste_bytes`, and return an `Imported` that names the blocks cut to the text limit (BUG-18).

### Fixed

- A property, tune or atom attribute value nests at most 64 levels (`Limits::value_depth`). An edit that would hold a deeper value is refused with `ModelError::Limit("value nesting")`; on load, remote update and import such a value is left out, the block and all its text are kept, and `Document::over_limit` flags the block. Every document the model holds is written to canonical JSON that reads back under the same limits, at up to 128 block levels (#45). `Limits` has a new field, so a `Limits { .. }` literal without `..Limits::default()` needs `value_depth`; readers that take in blocks from elsewhere can use the new `Document::import`.
- An anchor resolves to the start of a grapheme when a remote edit joined the text around it into one, instead of to an offset inside it; a decoded anchor whose position marker now falls inside a grapheme is moved the same way instead of refused (#167).
- A local edit that removes or moves blocks brings in at once a block left out for the limit on blocks or depth that now fits, as a fresh load of the same bytes would (#127).
- Recording an undo step takes the same work however long the history is; it used to add up the whole history each time (#135).
- `InlineText::from_runs` refuses runs whose lengths overflow instead of panicking in a debug build or accepting runs that do not cover the text in a release build (#57).
- Find matches a word-final sigma whatever its case: a search for `οδος` finds `ΟΔΟΣ`, and the other way round (#53).
- Text operations and `Store::anchor` refuse offsets inside a grapheme cluster; commands given such a selection by an input method replace just the selected part, and Enter inside a grapheme splits after it (#48).
- HTML export writes a heading level below 1 as `<h1>` (#43), an inline atom with its label (#46), and a paragraph, callout, toggle or other block that has children as a `<div>` holding the block's element and then its children, so no block is nested inside a `<p>` (#47).
- A bold, italic, strikethrough or underlined stretch that starts or ends on a space is written to Markdown with the space outside its delimiters (`a **b**`), so it reads back as the mark instead of literal delimiters; the space itself reads back unmarked (#128).
- Reading canonical JSON with many marks or atoms on one block takes time about linear in their number instead of growing with its square (#49).
- A canonical document written under a depth limit above about 62 reads back; the reader takes the nesting such a document needs, up to 128 block levels (#45).
