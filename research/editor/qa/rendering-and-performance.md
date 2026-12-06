# Test plan: Rendering and performance

## Scope

Drawing blocks through the text seam, flat rows, virtualization, the frame contract, selection, caret and decoration painting, scrolling, opening documents, both backends, themes, screenshots, and every budget in B16. Features: [features/rendering-and-performance.md](../features/rendering-and-performance.md). Design: [strategy/rendering-and-performance.md](../strategy/rendering-and-performance.md).

## Setup

- Fixtures: `corpus/tour.md`; generated documents of 1, 100, 5,000, 10,000 and 50,000 blocks (paragraphs of one sentence, as `crates/editor-blocks/examples/bench.rs` makes them); `mixed-10000`, to add: every built block type, nesting to depth 8, one 100 KiB block, one block with 5,000 marks; `wide.md`, to add: long lines that wrap, CJK, emoji, right-to-left and mixed-direction text.
- Builds: debug for behavior, release for timings. Both backends of the component library (default, and the `fast` feature).
- Machines: the Intel test Mac (budgets are stated for it), an Apple Silicon Mac, the 2-core Linux machine. Displays at scale 1 and 2.
- Themes: light and dark. Window sizes: 1200 by 800, 360 by 480, and a resize between them.
- Tools: `cargo run --release -p editor-gpui --example frames [blocks]`, `cargo run --release -p editor-blocks --example bench -- [blocks]`, `cargo run -p editor-gpui --example screenshot`. `cargo xtask report` and `cargo xtask screenshots` when built.
- Level: `view` is a headless window test in `crates/editor-gpui/tests`; `headless` is `crates/editor-blocks/tests` or `crates/editor-store/tests`; `hand` is on the test machines; `timing` is a recorded measurement, not a CI assertion.

## Cases

### Drawing blocks

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-RND-01 | Open the tour | Every text block is drawn and has geometry (bounds, line height) | view |
| QA-RND-02 | Each block type alone, empty and with text | An empty text block still has one line's height and a place for the caret | view |
| QA-RND-03 | Nested list four deep | Each level indented by one step (1.5 rem); bullets and numbers aligned | view |
| QA-RND-04 | Numbered items: three, a paragraph, two | Numbered 1, 2, 3 then 1, 2 at render; nothing stored | view |
| QA-RND-05 | Heading levels 1 to 3, quote, callout, code, divider, to-do ticked and unticked | Each drawn with its chrome from tokens | hand |
| QA-RND-06 | A callout with children | Pin today's look (children outside the background); the fix changes the screenshot | hand |
| QA-RND-07 | An unknown block type with text and with none | Drawn as text; nothing dropped; no panic | view |
| QA-RND-08 | Marks: each alone and all together; a link; highlight; the six colors | Drawn; an unknown color name draws as ordinary text | view |
| QA-RND-09 | `wide.md`: wrapping, CJK, emoji clusters, right-to-left | Wraps at the window width; clusters whole; right-to-left lines laid out right to left | hand |
| QA-RND-10 | Resize the window narrower and wider | Lines re-wrap; the first visible row stays put; the caret stays on its text | view |
| QA-RND-11 | Display scale 1 and 2; move the window between displays | Sharp text; the caret aligned with glyphs | hand |
| QA-RND-12 | Light and dark themes; switch while open | All colors change; no stale colors from a cache | hand |
| QA-RND-13 | Both backends | Same tests pass; screenshots match within tolerance | view |

### Rows and virtualization

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-RND-14 | Open 5,000 list items | Fewer than 200 leaves drawn | view |
| QA-RND-15 | Press Down 120 times | The caret stays in the window; drawn leaves stay under 200 | view |
| QA-RND-16 | Wheel 90 pixels | Rows move by exactly 90 pixels; rows scrolled away are no longer drawn | view |
| QA-RND-17 | Jump to the document's end (Command-Down) | Lands on the last block; one or two frames; no pass over every row | view |
| QA-RND-18 | Type in a block at row 3,000; split it; undo twice | Row count changes by one and back; only the changed span is spliced (counter when built) | view |
| QA-RND-19 | Delete 1,000 blocks in one transaction | The list shrinks; scroll position clamps; no blank frame | view |
| QA-RND-20 | Insert 100 rows above the viewport by a remote import | What the user reads does not move; the scrollbar thumb adjusts | view |
| QA-RND-21 | Rows of very different heights above the viewport get measured while scrolling up | No jump of the content under the pointer | hand |
| QA-RND-22 | More than 64 new rows at once | Unmeasured rows take the estimate again; the scrollbar spans about the right length | view |
| QA-RND-23 | Collapse a toggle with 500 descendants | 500 rows leave the list; expanding returns them; the document is unchanged and no undo step is made | view |
| QA-RND-24 | Collapse a toggle that holds the selection | The selection lets go of hidden blocks | view |
| QA-RND-25 | Turn a collapsed toggle into a paragraph (here or remotely) | Its children show | view |
| QA-RND-26 | Drag the scrollbar thumb from top to bottom quickly | No blank frames; rows drawn stay bounded | hand |

### Frame contract and caches

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-RND-27 | Type one character in a 5,000-block document | Leaves projected this frame: 1 (when the cache is built) | view |
| QA-RND-28 | Move the caret with the arrows inside one block | Leaves projected: 0; only the caret quad moves | view |
| QA-RND-29 | Let the caret blink for ten periods | Leaves projected: 0 | view |
| QA-RND-30 | Extend a selection across three blocks | Leaves re-projected: the blocks whose selection range changed | view |
| QA-RND-31 | Change the window width | Every visible leaf re-projects once; none off screen | view |
| QA-RND-32 | A debug assertion that paint performs no model or state write | Holds for a scripted session of every key and click | view |
| QA-RND-33 | A handler needs geometry for a row not yet drawn (reveal after a jump) | It asks for another frame; the caret is placed on that frame | view |
| QA-RND-34 | An external text change to one block through the store | Only that block is read again (`Store::full_reads` stays flat) | headless |

### Selection, caret and decorations

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-RND-35 | A text selection across wrapped lines and across blocks | Background ranges cover exactly the selected glyphs | hand |
| QA-RND-36 | A block selection of three rows, one nested | A halo around each row | hand |
| QA-RND-37 | The caret at a soft wrap after End, and after Home on the next line | Drawn at the end of the upper line, then the start of the lower, for the same offset | view |
| QA-RND-38 | The caret in an empty block, at the end of a line with trailing space, next to an emoji | Visible, 2 pixels wide, full caret height | hand |
| QA-RND-39 | Blink: type, then wait | Shown while typing; blinks after; any change shows it again | view |
| QA-RND-40 | The window loses focus | The caret hides or stops (pin); the selection stays painted | hand |
| QA-RND-41 | Search matches over a selection | Both visible; the current match distinguishable | hand |
| QA-RND-42 | Underline-style decorations (when a source exists) | Wavy, dotted and solid drawn under the right glyphs, across wraps | hand |

### Scrolling

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-RND-43 | Type at the bottom edge until the text wraps past the window | The view scrolls to keep the caret visible | view |
| QA-RND-44 | Arrow up past the top | Scrolls by the smallest amount that shows the caret | view |
| QA-RND-45 | Drag a selection below the window and hold | Keeps scrolling and extending; stops on release | view |
| QA-RND-46 | Drag a block by its handle past the bottom | Not built: no scrolling. Pin until it is | view |
| QA-RND-47 | Wheel while a popover is open | See the chrome plan; rows scroll normally | view |
| QA-RND-48 | Page Up, Page Down | To decide: not bound today (`docs/keys.md`) | view |
| QA-RND-49 | Scroll at the document's ends | No overscroll past the last row beyond the theme's allowance; no negative offset | view |
| QA-RND-50 | Two editors in one window with separate scroll handles | Each scrolls alone | view |

### Opening

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-RND-51 | `EditorState::load` on saved bytes | The read happens on a background task; the view shows the document when ready | view |
| QA-RND-52 | Bytes that are not a document | Refused with an error value; the view stays as it was | view |
| QA-RND-53 | `save_top`, then `preview`, then `set_state` with the whole document | The top shows at once and is read-only; the swap keeps the scroll position; editing works after | view |
| QA-RND-54 | A top that is not a document | Refused | view |
| QA-RND-55 | Type during the preview | Nothing changes; no keystroke is replayed later (pin) | view |
| QA-RND-56 | Swap while the user has scrolled the preview | To decide: keep the row under the top edge if it exists in the whole document | view |
| QA-RND-57 | Open 50,000 blocks | A skeleton (when built), then the document; the drawing thread is never blocked longer than a frame | hand |

## Edge cases

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-RND-58 | A document of one empty paragraph | One row, a caret, the hint | view |
| QA-RND-59 | One block of 1 MiB of text | Opens; typing in it is recorded; no editor work in proportion to the rest of the document | timing |
| QA-RND-60 | One block with 10,000 marks | Draws; frame time recorded | timing |
| QA-RND-61 | Nesting at depth 32 in a 360-pixel window | Text still has width or scrolls sideways by rule (to decide); no negative widths | view |
| QA-RND-62 | Window of zero height or width; minimized | No panic; no rows drawn | view |
| QA-RND-63 | 50,000 rows each a different height | Scrollbar and jumps still work | hand |
| QA-RND-64 | A row taller than the window (a long code block) | Scrolls inside the row smoothly; the caret reveal works within it | view |
| QA-RND-65 | Every block collapsed under one toggle | One row; expand restores all | view |
| QA-RND-66 | ReadOnly and preview | Same drawing, no caret blink requirement change (pin whether a caret shows) | view |
| QA-RND-67 | Compact preset in a 40-pixel-high host box | Draws and scrolls; grows when built | view |
| QA-RND-68 | Font missing a glyph | Fallback glyph; row height stable | hand |
| QA-RND-69 | A zero-width joiner sequence split by a mark boundary | Drawn as one cluster or two by the seam's rule; the caret never lands inside | hand |

## IME

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-RND-70 | Compose Japanese text mid-paragraph | The marked text is drawn with its underline in place; one leaf re-projects per composition update | hand |
| QA-RND-71 | The candidate window's position | Under the composing range, from leaf geometry (`bounds_for_range`); follows a scroll | hand |
| QA-RND-72 | Compose at the bottom edge so the line wraps | The view scrolls to keep the composition visible | hand |
| QA-RND-73 | Compose in a block while the row above grows by a remote edit | The composing text stays under the eye; the candidate window follows | hand |
| QA-RND-74 | Compose, then scroll the block out of view and back | The composition is still there; the row was rebuilt from state | hand |
| QA-RND-75 | Caret blink during composition | To pin: steady while composing | hand |

## Collaboration conflicts

| ID | Steps | Expected | Level |
|---|---|---|---|
| QA-RND-76 | A remote update of 100 operations far above the viewport | Under 4 ms; no visible movement; rows drawn unchanged | view |
| QA-RND-77 | A remote update edits the block the caret is in | One leaf re-projects; the caret (an anchor) is where it should be | view |
| QA-RND-78 | A remote update deletes the rows in view | The view shows what is now there; the scroll position clamps; the selection settles on a valid position | view |
| QA-RND-79 | A remote update arrives while the user drags the scrollbar | The thumb does not fight the pointer | hand |
| QA-RND-80 | A remote update arrives during a drag selection with auto-scroll | The selection keeps extending from its anchor | view |
| QA-RND-81 | A remote update arrives between render and paint of a frame | Applied before the next render; paint of the current frame reads only its own data | view |
| QA-RND-82 | A remote peer turns a collapsed toggle into a paragraph and back | Children show, then the block is open as a toggle again | view |
| QA-RND-83 | Three replicas typing in the same visible paragraph | Each view projects one leaf per applied update; all converge | view |
| QA-RND-84 | Remote carets and selections (when built) | Drawn as decorations; moving one re-projects only its blocks | view |

## Performance budgets

Budgets are for the Intel test Mac, release build (B16). CI asserts the counters; timings are recorded and written to `docs/status.md`.

| Measure | Budget | Counter asserted in CI | Timing, how taken |
|---|---|---|---|
| Keystroke to frame, 5,000 blocks | p95 under 8 ms | Leaves projected per keystroke is 1; rows built is the rows in view | `frames` example: 200 keystrokes, p50 and p95 of the editor's share; the renderer's share from the frame timer by hand |
| Blocks re-projected per keystroke | 1 leaf | The counter itself | n/a |
| Open 10,000 blocks to first frame | Under 150 ms, off the main thread | Full reads on the drawing thread: 0; rows built on the first frame is the rows in view | `frames` example: with and without a saved top |
| Open 50,000 blocks | Under 1 s behind a skeleton | Same | `frames` example at 50,000 |
| Scroll | 60 fps, no blank frames | Rows measured per wheel step is bounded by rows entering the overdraw | A scripted wheel run of 10 s; frames over 16.7 ms counted; blank frames checked by sampling a pixel row by hand |
| Apply a remote update of 100 operations | Under 4 ms | Leaves projected equals visible blocks touched | `bench` for the store; `frames` with an import step for the view |
| Memory, 10,000 blocks, no images | Under 90 MB | Cached nodes are at most rows in view plus overscan | Resident size after open and after scrolling the whole document |
| Background snapshot of 10,000 blocks | Under 150 ms, never on the main thread | Snapshot calls on the drawing thread: 0 | `bench` example |
| Find, replace all, paste of 100 blocks | See their plans | See their plans | `frames` with steps |

Limits that bound the worst case (B19): 50,000 blocks, depth 32, 1 MiB of text and 10,000 marks per block. Each is exercised by an edge case above.

A regression is: any counter above its bound in CI, or a timing more than 20 percent worse than the last recorded run on the same machine.

## Automation

Covered today: QA-RND-01 (`every_text_block_is_drawn_with_geometry`), 14 to 18 in part (`only_the_rows_in_view_are_drawn`), 43, 44 (`the_caret_is_scrolled_into_view`) in `crates/editor-gpui/tests/view.rs`; 02, 58 (`empty.rs`); 37 (`wrap.rs`, `home_and_end_stop_at_the_visual_line`); 39, 45 (`pointer.rs`); 23 to 25 (`tier_two.rs`); 51 to 54 (`open.rs`, `preview.rs`); 34 (`text_changes_from_outside_refresh_only_their_blocks` in `crates/editor-store/tests/store.rs`); 08 in part (`color.rs`). Both backends run the view tests.

To add: the projection counter and cases 27 to 31; a rows-spliced counter for 18 to 20; a paint-writes-nothing assertion (32); a remote import step in view tests for 76 to 83; `cargo xtask report` to run the timings and print the table above; `cargo xtask screenshots` for 05, 06, 09, 12, 35, 36 over the corpus in light and dark, with every changed image looked at.
