# Status, 9 December 2026 (after release candidate 1.0.0-rc.5)

The entries of that day after 1.0.0-rc.5, up to the first step of the extension API, newest first. Later entries are in `status.md`; earlier ones in [`status-2026-12-09-rc5.md`](status-2026-12-09-rc5.md).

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
