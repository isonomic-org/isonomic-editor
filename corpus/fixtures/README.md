# Fixtures

Small input files with the output each is expected to give, replayed by
`crates/editor-blocks/tests/fixtures.rs`, one test per folder:

| Folder | Input | Expected | What is checked |
| --- | --- | --- | --- |
| `markdown-in` | `.md` | `.tree` | The block tree the Markdown reader makes |
| `markdown-out` | `.md`, `.json` | `.out.md` | The Markdown the writer makes; when reading it back does not give the same tree, or writing that again not the same text, the expected file ends with what it gives |
| `html-out` | `.md`, `.json` | `.html` | The HTML export |
| `html-in` | `.html` | `.tree` | The block tree the HTML reader makes |
| `paste` | `.paste` | `.tree` | The tree and selection after pasting Markdown or plain text |
| `input-rules` | `.keys` | `.tree` | The tree and selection after typing, with the input rules |
| `manifests` | `.json` | `.out` | What the manifest reader makes of a declared block, or the fault it names (`crates/editor-blocks/tests/manifests.rs`) |

A `.tree` file lists each block with its type and properties, its text
one run per line with the run's marks (`| "text" bold`), then where the
selection is in it (`‸ 5` for a caret at byte 5, `«` and `»` for the
anchor and head of a range), then its children, indented. A table lists its columns (`-` or the alignment, then `@` and any width), then each row by number with, for each cell that has text, its column number and its runs (`0 | "text" bold`).

A `.paste` or `.keys` file starts with a document in Markdown in which
`‸` marks the caret, or `«` and `»` the anchor and head of a range.
A line `==== markdown` or `==== plain` follows, then the pasted text up
to the end of the file, without the file's last line end; or a line
`==== keys`, then the keys typed: each character is typed with the input
rules run after it, `⏎` is Enter, `⌫` Backspace, `⇥` Tab, `⇤` Shift-Tab,
`↶` undo and `↷` redo, and line ends are ignored.

## Updating

`UPDATE_GOLDEN=1 cargo test -p editor-blocks --test fixtures` writes the
expected file of every case anew. Read the whole diff before committing:
each changed output is either an intended change, said so in the pull
request, or a bug to fix.

## Known defects

`known.txt` in a folder lists cases that show an open defect, one line
each: `<case> #<issue> <what is wrong>`. The expected file of such a case
holds the correct output, written by hand; updating never rewrites it.
The case passes while the output differs and fails once it matches, so
the fix removes the line. Only that is checked: while a case is
known, its actual output is not compared with anything, so a change to
it goes unnoticed until it matches. A defect found in a covered area adds a case.

Every file stays under 20 KB.
