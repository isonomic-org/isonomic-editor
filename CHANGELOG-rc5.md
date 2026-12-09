# Changelog: 1.0.0-rc.5

Later versions are in [`CHANGELOG.md`](CHANGELOG.md).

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
