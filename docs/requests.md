# Requests to other repositories

What Isonomic Editor needs from repositories it does not own. Each is written to be filed as it stands, with what building the view taught. The requests to the component library are worked on in that repository directly; S1 is filed.

## To Isonomic UI: the text seam

The editor draws every block through the text seam (`base::text::editor_host`) and reads each leaf's geometry back. That works today for drawing, the caret, selection, pointer placement and input methods. These are the gaps.

### R4. Bidirectional text: geometry and wrapping

**Need.** Four changes, in this order of use:

1. **Rows wrapped in reading order.** Where a line is cut is decided on the characters as they are read; each row is then put in visual order by itself (rules L1 and L2 of the Unicode bidirectional algorithm). This reaches into the framework's text layout, which shapes a whole hard line and cuts it.
2. **Position for an offset.** `position_for_caret` and `position_for_index` give the edge of the character at the offset, whichever way its run reads. Where two directions meet, one offset has two places: `Upstream` is the trailing edge of the character before it, `Downstream` the leading edge of the character after it. In a right-to-left run the leading edge is the right one.
3. **Offset for a point.** `caret_for_position` and `index_for_position` find the character whose drawn extent holds the point, pick its nearer edge, and answer with the affinity of that edge as above. The same holds for each piece of a paragraph with inline atoms.
4. **A base direction the host can give,** for shaping and wrapping (today it is the first strong character of each hard line), with list markers and quote bars drawn on the side the paragraph starts.

**Why.** Right-to-left languages.

**Today.** One line of mixed text is shaped and painted in the right order, a selection in it is painted as the several boxes it takes, and `Paragraph::with_direction` puts rows at the right. But the layout is cut in the order glyphs are drawn, so a paragraph that reads right to left and is longer than one row loses its beginning or runs out of its row. And both directions of the geometry take a glyph's byte index to grow with its x: in right-to-left text the caret is drawn beside the wrong letter, and a click, Up and Down land on the wrong one.

**The editor's side is ready.** It works out each block's direction, moves the caret by what is drawn without asking the geometry (`editor_model::visual_step`), and keeps the caret's affinity in the terms of 2. When these land: move the pin; take Home and End from the line edges again in text with right-to-left characters (`motion.rs`, `table_motion.rs`); keep the affinity a click answers with; drop the markers and quote bar the view draws itself (`crates/editor-gpui/src/direction.rs`).

**Check with.** Hebrew, Arabic with vowel marks (several glyphs in one character), digits in right-to-left text, and both nestings (`abc אבג def`, `אבג abc דהו`), each on one row and wrapped: for every offset and affinity, the caret's place maps back to the same offset and affinity.

### R5. HTML and custom flavors on the clipboard

**Need.** To write and read an HTML flavor, and a custom flavor for a typed payload.

**Today.** The clipboard carries text with metadata, images and file paths. The editor copies Markdown and pastes it back, so structure and marks survive inside the editor and in anything that takes Markdown, and nothing richer reaches or comes from other apps. The editor side is ready: a copy gives the selection as HTML (`Editor::selection_html`) and HTML pastes through the allow-list (`Command::PasteHtml`); once the clipboard carries an HTML flavor, the copy and paste keys use them.

**Shared with** Isonomic Grid's request G1.

### R6. A host-owned leaf, exposed to assistive technology

**Need.** For the leaf that holds the caret: its text, the selection and the caret, exposed through the accessibility tree.

**Why.** Screen readers. Blocks only the last milestone.

## To the SDK

### S1. A documents interface

Filed as isonomic-org/isonomic-sdk#71.

**Need.** In the SDK's app crate, behind the `editor` feature that already reserves an empty `editor` module: a way to open a document by ID and get its snapshot bytes, to send local updates and receive remote ones as they arrive, and to write a history checkpoint. The editor's store already imports and exports snapshots and updates in the replicated format, so the interface carries opaque bytes and never needs to know what is in them.

**Also to decide.** Where the adapter lives. The SDK and this engine are both GPL-3.0-or-later since 28 Nov 2026, so the licence no longer decides this; keeping the SDK free of engine dependencies still does. Recommendation: the adapter lives where both are already linked, or in a GPL crate of its own, and the SDK's own code stays free of engine dependencies beyond the feature-gated re-export.

**Label.** A shared-contract change: `needs-master`.
