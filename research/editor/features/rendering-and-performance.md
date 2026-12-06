# Features: Rendering and performance

Specification: B9, B16, B2 rules 6 and 16, B17 (screenshots), B19. Strategy: [strategy/rendering-and-performance.md](../strategy/rendering-and-performance.md). Test plan: [qa/rendering-and-performance.md](../qa/rendering-and-performance.md). References: [references/rendering-and-performance.md](../references/rendering-and-performance.md).

| ID | Feature or interaction | Status | In our code |
|---|---|---|---|
| RND-01 | Every text block drawn through the component library's text seam, one node per block under a stable identity (the block ID) | done | `node_for` in `crates/editor-gpui/src/nodes.rs`; leaf keys in `SharedKeys` (`crates/editor-gpui/src/rows.rs`); test `every_text_block_is_drawn_with_geometry` in `crates/editor-gpui/tests/view.rs` |
| RND-02 | Leaf geometry read back each frame: bounds, line height, offset for a point, point for an offset, soft-wrap affinity | done | `Surface::prepaint` in `crates/editor-gpui/src/surface.rs`; `EditorView::caret_point` |
| RND-03 | Flat rows: one row per block with its depth; nesting is indentation | done | `Rows::row`, `INDENT_REMS` in `crates/editor-gpui/src/rows.rs` |
| RND-04 | A collapsed toggle hides its descendants' rows; collapsing is the view's and is not saved | partial | `crates/editor-gpui/src/toggle.rs`; tests `crates/editor-gpui/tests/tier_two.rs`. Not yet checked on macOS |
| RND-05 | Only the rows in view, plus an overdraw margin, are turned into elements | done | `ListState::new(.., px(OVERDRAW))` in `crates/editor-gpui/src/view.rs`; test `only_the_rows_in_view_are_drawn` (5,000 rows, fewer than 200 leaves drawn) |
| RND-06 | Row index: the UI framework's list state, a balanced tree of row heights; offset to row and back in O(log n) | done | `EditorView::list`; the UI library's virtual list is not used (B9) |
| RND-07 | The view tells the list which rows changed: the span between the longest unchanged start and end | done | `self.list.splice(start..old.len() - end, added)` in `crates/editor-gpui/src/view.rs` |
| RND-08 | Unmeasured rows take one estimated height; past 64 new rows at once the estimate is applied again | done | `ROW_ESTIMATE` in `surface.rs`, `ESTIMATE_ABOVE` in `view.rs` |
| RND-09 | An estimate from text length and width | missing | B9 says it is not built |
| RND-10 | Scroll position kept as a row and a distance into it, so the first visible row stays put when heights above settle | done | The list state's own anchoring; the wheel case in `only_the_rows_in_view_are_drawn` |
| RND-11 | The caret is scrolled into view after it moves | done | `scroll_to_reveal_item` in `view.rs`; test `the_caret_is_scrolled_into_view` |
| RND-12 | Drag selection scrolls at the edges | done | Test `a_drag_held_past_the_bottom_keeps_scrolling` in `crates/editor-gpui/tests/pointer.rs` |
| RND-13 | Scrollbar from the component library over the same scroll handle | done | `ui::base::Scrollbar` in `view.rs` |
| RND-14 | Projection cache: a block's node cached by (block revision, width, font metrics); a keystroke rebuilds one leaf | missing | `crates/editor-gpui` keeps no cache; every drawn row's node is built each frame. The snapshot has a revision per block to key on |
| RND-15 | Counter test: one leaf re-projected per keystroke | missing | B16 names it; only drawn leaves are counted (`drawn_leaves`) |
| RND-16 | Frame contract: handlers change the model, render builds rows, paint only reads | done | `Surface` (`request_layout`, `prepaint`, `paint`); shared frame state is written in prepaint |
| RND-17 | Text selection painted as background ranges inside leaves | done | Highlights passed to `node_for` |
| RND-18 | Block selection painted as a halo around rows | partial | Drawn per row in `rows.rs`; not yet checked on macOS (FEATURES 37) |
| RND-19 | The caret: two pixels wide from leaf geometry, painted by the surface | done | `CARET_WIDTH`, `Surface::paint`. The width is a constant, not a theme token |
| RND-20 | Caret blink from the theme, restarted by any change | done | `crates/editor-gpui/src/blink.rs`; test `the_caret_blinks_and_any_change_shows_it_again` |
| RND-21 | Every empty text block has a line and a caret | done | Test `every_empty_text_block_has_a_line_and_a_caret` in `crates/editor-gpui/tests/empty.rs` |
| RND-22 | Decorations: search matches as background ranges | done | `crates/editor-gpui/src/find.rs` |
| RND-23 | Decorations: spell-check, comments, suggestions (underline styles), ghost text | missing | Styles are met by R2 in the component library; no decoration source uses them |
| RND-24 | Remote carets and selections as decorations | missing | Presence is M5 |
| RND-25 | Block chrome inside the row: bullets, numbers computed at render, to-do boxes, toggle triangles, callout icon and background, quote | partial | `rows.rs`, `nodes.rs`; a callout's children are drawn outside its background (FEATURES 48); gutter decoration joining across rows is not built |
| RND-26 | Code colored by its language | missing | The language is stored; the highlighter is not wired (FEATURES 47) |
| RND-27 | Islands (tables, columns) as one row that lays out its own children; embeds as one row hosting an element | missing | M3 |
| RND-28 | Unknown block types drawn | partial | Drawn as text, not as a generic placeholder block (FEATURES 6) |
| RND-29 | Opening saved bytes off the main thread | done | `EditorState::load` in `crates/editor-gpui/src/open.rs`; test `a_saved_document_opens_in_the_background` |
| RND-30 | First screen from a saved top, then the whole document swapped in | done | `save_top`, `preview`, `EditorView::set_state`; test `a_preview_shows_the_top_and_the_whole_document_takes_over` |
| RND-31 | Open a 10,000-block document to first frame under 150 ms | partial | About 8 ms with a saved top; about 250 ms without, on the Intel Mac (B16) |
| RND-32 | Open a 50,000-block document under 1 s behind a skeleton | missing | 1.3 s at 49,000 blocks, store alone; no skeleton |
| RND-33 | Keystroke to frame under 8 ms p95 at 5,000 blocks | partial | 2.9 ms a frame at 10,000 blocks for the editor's share (`docs/status.md`); the renderer's share is not measured |
| RND-34 | Scroll at 60 fps with no blank frames | partial | Not measured; overdraw of 600 pixels guards against blanks |
| RND-35 | Apply a remote update of 100 operations under 4 ms | partial | 1.1 ms for the store alone; the view's share is not measured |
| RND-36 | Memory under 90 MB at 10,000 blocks | partial | 21 MB for the store after a cold open; the view is not measured |
| RND-37 | Background snapshot of 10,000 blocks under 150 ms, never on the main thread | partial | 62 ms measured; `EditorState::save` is called where the host calls it |
| RND-38 | Timings recorded by `cargo xtask report` | missing | `xtask` has `deps` and `sizes` only; timings come from the `frames` and `bench` examples |
| RND-39 | Screenshots of the corpus, light and dark, by `cargo xtask screenshots` | missing | An example renders one PNG (`crates/editor-gpui/examples/screenshot.rs`); no xtask, no dark set |
| RND-40 | Both backends of the component library build and pass | done | Feature `fast` in `crates/editor-gpui/Cargo.toml`; `docs/PROGRESS.md` |
| RND-41 | Tokens only in view code | partial | Theme colors and rems are used; `CARET_WIDTH` and `OVERDRAW` are raw pixel constants |
| RND-42 | Right-to-left and bidirectional layout | partial | Laid out by the component library; caret movement waits on R4; untested here |
