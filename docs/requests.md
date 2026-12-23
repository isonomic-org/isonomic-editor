# Requests to other repositories

What Isonomic Editor needs from repositories it does not own. Each is written to be filed as it stands, with what building the view taught. The requests to the component library are worked on in that repository directly; S1 is filed.

## To Isonomic UI: the text seam

The editor draws every block through the text seam (`base::text::editor_host`) and reads each leaf's geometry back. That works today for drawing, the caret, selection, pointer placement and input methods. These are the gaps.

### R4. Bidirectional text: what is left

The geometry, wrapping in reading order, a base direction from the host, and markers and quote bars at the side a paragraph starts are in the component library at the pinned commit, and the editor uses them. Three things are left:

1. **Glyphs in either order.** `drawn_glyphs` in the framework copy's `bidi_wrap.rs` takes a glyph's width from the next glyph's place, which holds only where a line's glyphs are listed from its left. The Linux text system lists a right-to-left line from its right, so every width is zero and the letters of a wrapped paragraph are drawn over each other. Sorting the glyphs by their place first (a stable sort) mends it. `editor-gpui/tests/e2e_direction` shows it with the real text system.
2. **The number of a list item** that starts at the right is drawn with its full stop at the right of the number. It belongs at the left.
3. **Not covered yet:** the optional faster backend, and the base direction of text beside inline atoms in one paragraph, which each piece still takes from its own first letter.

### R5. HTML and custom flavors on the clipboard

**Need.** To write and read an HTML flavor, and a custom flavor for a typed payload.

**Today.** The clipboard carries text with metadata, images and file paths. The editor copies Markdown and pastes it back, so structure and marks survive inside the editor and in anything that takes Markdown, and nothing richer reaches or comes from other apps. The editor side is ready: a copy gives the selection as HTML (`Editor::selection_html`) and HTML pastes through the allow-list (`Command::PasteHtml`); once the clipboard carries an HTML flavor, the copy and paste keys use them.

**Shared with** Isonomic Grid's request G1.

## To the SDK

### S1. A documents interface

Filed as isonomic-org/isonomic-sdk#71.

**Need.** In the SDK's app crate, behind the `editor` feature that already reserves an empty `editor` module: a way to open a document by ID and get its snapshot bytes, to send local updates and receive remote ones as they arrive, and to write a history checkpoint. The editor's store already imports and exports snapshots and updates in the replicated format, so the interface carries opaque bytes and never needs to know what is in them.

**Also to decide.** Where the adapter lives. The SDK and this engine are both GPL-3.0-or-later since 28 Nov 2026, so the licence no longer decides this; keeping the SDK free of engine dependencies still does. Recommendation: the adapter lives where both are already linked, or in a GPL crate of its own, and the SDK's own code stays free of engine dependencies beyond the feature-gated re-export.

**Label.** A shared-contract change: `needs-master`.
