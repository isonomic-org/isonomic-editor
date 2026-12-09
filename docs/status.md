# Status

Newest first.

## 2026-12-09: extension API, step 4 (second half): extensions in the embed crate

- `isonomic-editor` has an `extend-preview` feature. With it, `extend::Extensions` holds an app's block specs, checked once by `ExtensionsBuilder::build` (`RegisterError` names the first fault), and `Options::extensions` gives them to an editor: `Editor::new`, `from_markdown` and `open` make it with the standard set and the app's types, and `Editor::load` keeps them. `extend` re-exports what a spec is written with (`BlockSpec`, `BlockSchema`, `PropDef`, `PropRule`, `MenuEntry`, `BlockRef` and the rest). Without the feature nothing changes.
- `docs/api.md` describes it as a preview. Tests: `isonomic-editor/tests/extend.rs` (run with the feature, as CI does) and a doc example in `extend`.

## 2026-12-09: extension API, step 4 (first half): an app's block specs

- `editor_blocks::Specs` holds the standard set and an app's specs. `Specs::with` checks the app's: each type has an app's name (`namespace.name`, not in the `isonomic` namespace, not a standard name), matches its spec's name, is registered once with a sound schema, and has menu entries only for itself; the first fault is named (`RegisterError`, now with `Menu`). A built set is cheap to clone and never changes.
- The editor state keeps its `Specs`: its store is made with their registry and its insert menu and the block menu's turn-into rows offer their types. `EditorState::new_with`, `from_markdown_with`, `open_with` and `over_with` take a set; the constructors without `_with` use the standard set, as before.
- Not yet: `Extensions` and `Options::extensions` in `isonomic-editor`, behind the `extend-preview` feature, which is the other half of step 4.
- Tests: `editor-blocks/tests/specs.rs`, `editor-gpui/tests/app_types.rs` (an app type offered and inserted from the insert menu, and among the turn-into types).

## 2026-12-09: extension API, step 1: names, property rules, checked registration

- `editor_model::names` holds the naming rule of B23: a segment is `[a-z][a-z0-9_]*` of at most 32 bytes, an app's name two to four segments of at most 64 bytes outside the `isonomic` namespace, a standard name one segment, and keys starting with `$` are the editor's.
- `PropDef` gains an optional `PropRule` (`Range`, `MaxBytes`, `OneOf`, `Items`) and `fits`. `Registry::register` checks a type before it goes in (its name, not twice, version at least 1, at most 64 properties, each named by one segment, once, with a default that fits) and returns `RegisterError`; `editor_blocks::try_registry_of` names a fault in a set, and `registry_of` leaves a refused spec out. `editor_commands::set_prop` now also checks the rule.
- `Document::block_ref` and `BlockRef::prop` read a declared property as stored when it fits and as its default otherwise; undeclared properties and types nobody registered read as stored. Nothing is checked on write yet (step 2).
- Tests: `editor-model/tests/registration.rs`, `editor-blocks/tests/registry.rs`.

## 2026-12-09: a Compact editor grows with its text

- With the Compact preset the rows list sizes itself to its rows (the list's inferred sizing) and the editor and its wrapper take that height instead of filling their parent, so a message box grows as lines are added and shrinks as they go (`EditorState::grows`). The Document preset fills its parent and scrolls, as before; ReadOnly keeps what the editor did, so a compact editor made read-only keeps growing (`EditorState::grows`, `set_grows`; `isonomic-editor` sets it from `Mode::Compact`, read-only or not).
- `EditorView::rows_bounds` gives where the rows were laid out in the last frame. Tests in `editor-gpui/tests/compact_grows.rs`.

## 2026-12-09: extension API designed

- The design of custom block types and the host interface is in the specification: `docs/spec/extension.md` (B23 to B26: block types and registration, block views, formats and paste, commands) and `docs/spec/extension-host.md` (B27 to B31: limits and faults, versions, the host, which crate holds what, and the order to build it in, fourteen small steps). B6 and B13 point to it. No code changed.
- What it settles: app types are named `namespace.name` and registered once, before a document opens, in one `Extensions` value given through `Options`; a type nobody registered is kept whole and drawn as an unknown block; a view draws its block and edits only by handing back an `Edit`; no format needs app code; a block's schema version travels as the reserved property `$version`; a panic or a slow view costs the view, never the data.

## 2026-12-09: block backgrounds from the block menu

- The block menu has a row of background swatches, between its types and its block actions: "None" and six theme colors. Pressing one, or reaching it with Up and Down and pressing Enter, sets the block's `background` tune (`editor_blocks::BACKGROUND_TUNE`, names in `BACKGROUNDS`) through the new `editor_commands::set_tune`, one undo step; the row is drawn on the light theme color of that name. A name the view does not know draws no background.
- The block menu is held to the space below where it opens (at least twelve rems) and its rows scroll past that, so its last rows never fall outside the window; the end-to-end scenario `copy_link_and_follow_it` checks that it fits and reaches Copy link with Up and Enter.
- Text alignment, the other tune the specification names first, needs the component library's text element to align lines; it is asked for there.
- Tests: `editor-blocks/tests/tunes.rs` (the command on block selections and a caret, JSON round trip) and two view tests in `editor-gpui/tests/block_menu.rs` (menu, undo and redo, keys and Enter).

## 2026-12-09: scrolling while blocks are dragged

- Blocks dragged by their handle and held past the top or the bottom scroll the rows each frame, as a drag selection does, and where they would go follows the row now at the edge; letting go there moves them (`drag.rs`, `motion.rs`).
- New end-to-end scenario `a_block_dragged_past_the_bottom_scrolls` (93 in all): the first of 80 paragraphs, held past the bottom, lands past the 30th.

## 2026-12-09: end-to-end suite through the shared UI QA workflow

- `.github/workflows/editor-e2e.yml` calls the organization's shared UI QA workflow at a fixed commit, on Linux and Windows, every night and by hand, instead of a matrix of its own; macOS stays off. Each system's `runs/editor/` folder is uploaded as `ui-qa-linux` and `ui-qa-windows` (#98).

## 2026-12-09: end-to-end suite nightly on Linux and Windows

- `.github/workflows/editor-e2e.yml` runs the end-to-end suite every night on Linux and Windows, and by hand; macOS runs only when started by hand with the `macos` input (default off), never on the nightly run (#98).

## 2026-12-09: Markdown code spans bind before marks

- The inline Markdown reader finds the code spans of a stretch once, the way it reads them (a run of backticks not escaped, to the next run of as many), and a search for the closer of bold, italic, strikethrough, underline or highlight skips over them (#185). So ``*a `*` b*`` reads as italic around code holding `*`. Link text and addresses are found as before.
- The count of asterisks that decides how a run of three closes bold and italic together skips code spans too.
- The writer writes a link address that holds a backtick in angle brackets with the backtick escaped, so the backtick starts no code span. A raw backtick in an address written by hand can still pair with a later one and hide a mark's closer; the text is kept.
- New tests in `editor-blocks/tests/markdown_code_in_marks.rs`, among them a seeded round trip over bold, italic, strikethrough and code laid over text made of asterisks, underscores, backticks, `=` and `~`.

## 2026-12-09: deeply nested blocks carried in Markdown

- The Markdown reader reads the canonical JSON in a tagged fence with the canonical reader's parser, under the document's limits on block depth and value nesting (#183). Before, the fence was parsed with a fixed nesting limit, so 31 levels of blocks without a Markdown form, each holding a value 64 levels deep, came back as one code block holding their JSON.
- New test in `editor-formats/tests/nesting.rs`: 31 levels of such blocks write to Markdown and read back with their IDs, depths, properties and text, on a 2 MiB stack.

## 2026-12-09: Markdown list items indented with tabs

- The Markdown reader counts a tab before a list marker to the next multiple of four columns (#184): `- a`, then a tab and `- b`, reads as `b` nested under `a`, as with four spaces; before, the line read as a paragraph. The specification (B12) says so.
- New tests in `editor-blocks/tests/markdown_tabs.rs`; the case of a tab before `- b` in `markdown_markers.rs`, which expected a paragraph, is gone.

## 2026-12-09: release candidate 1.0.0-rc.5

- The `isonomic-editor` crate is at 1.0.0-rc.5, tagged `v1.0.0-rc.5`. The CHANGELOG section names what changed since 1.0.0-rc.4; `docs/integration.md` pins the new tag and keeps its list of what was fixed since 1.0.0-rc.4.

## 2026-12-09: deeply nested values from other replicas

- The store reads a property, tune or atom attribute value from the replicated form at most 256 levels deep (`convert::MOST_VALUE_LEVELS`), with null in place of what lies past that. Deeply nested values from other replicas or loaded bytes are so handled without unbounded recursion; such a value is past the model's nesting limit (64 by default), so it is left out and its block kept and flagged, as before for values past the limit. A store holds `Limits::value_depth` to at most 255, so this holds under any limits an app gives.
- New tests in `editor-store/tests/deep_remote_values.rs`: values nested 100,000 levels deep in properties, tunes and atom attributes, by full load and by merge, keep the block and its text, and a fresh load of the result agrees.

## 2026-12-09: Markdown line breaks inside a paragraph

- The Markdown writer writes a line break inside a paragraph as a backslash at the end of the line, and the reader reads a line that ends in an unescaped backslash, or in two spaces, as ending in a line break (#146). It used to read back as a space. The line after a break keeps the spaces it starts with; other line ends still read as one space. Line breaks at the end of a paragraph, and whitespace after them, are not written, as the reader drops them.
- Code-marked text that holds a line break is written as one code span per line, with the break between them, so a line inside it never starts with text the reader could take for a block marker. A mark that starts or ends on such a break moves off it, as it does off a space. The handling of whitespace next to delimiters moves to `editor-formats/src/markdown_flank.rs`, so `markdown.rs` stays under the size limit.
- New tests in `editor-blocks/tests/markdown_lines.rs`, among them a seeded round trip over paragraphs with line breaks, spaces, backslashes, block markers and bold, italic and code ranges; new fixture cases `markdown-in/paragraph-line-breaks` and `markdown-out/paragraph-line-breaks`.

## 2026-12-09: Markdown bold and italic runs, underscores inside words

- The Markdown reader reads a run of three or more asterisks that ends bold and italic together as closing both: `**bold *both***` is bold "bold " and bold italic "both" (#147); it used to read bold "bold *both" and a literal `*`. Inside such a run, the marks still open inside close first and what is left opens what follows (`*a***b**`, `*a **b*****c**`); bold opened by such a run whose text would leave an italic open is read as italic around bold (`***a** b*`).
- An underscore after a letter or digit does not open italic or bold, and one before a letter or digit does not close it, so `snake_case_name` stays as text (#148).
- The writer writes italic that touches bold as `_a_` only where no letter or digit stands outside it; failing that, the bold it touches as `__a__` where none stands outside that; and otherwise with asterisks that run together, which the reader now pairs as written. The case `markdown-out/marks-overlapping` changes to `**ab*cd***_ef_`.
- New tests in `editor-blocks/tests/markdown_emphasis.rs`, among them a seeded round trip over bold, italic, strikethrough and link ranges on text with no spaces (letters, digits, `_` and `*`), so every delimiter stands next to a word: text and marks read back, and a second round writes the same; new fixture cases `markdown-in/marks-bold-ending-in-italic`, `markdown-in/underscores-inside-words` and `markdown-out/italic-then-bold-inside-a-word`.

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

Earlier entries: [`status-2026-12-09-rc4.md`](status-2026-12-09-rc4.md), [`status-2026-12-09-rc3.md`](status-2026-12-09-rc3.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-04.md`](status-2026-12-04.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-26.md`](status-2026-11-26.md), [`status-2026-11-25.md`](status-2026-11-25.md).
