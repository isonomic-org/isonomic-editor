# Features: Formats

Specification: B12, B5 (sync, wire), B17, B19. Strategy: [strategy/formats.md](../strategy/formats.md). Test plan: [qa/formats.md](../qa/formats.md). References: [references/formats.md](../references/formats.md).

| ID | Feature or interaction | Status | In our code |
|---|---|---|---|
| FMT-01 | Canonical JSON out: a tree of `{id, type, props, tunes, content, children}` tagged `isonomic.doc/1` | done | `to_json`, `to_json_string` in `crates/editor-formats/src/json.rs`; golden `corpus/tour.json` |
| FMT-02 | Canonical JSON is deterministic: object keys sorted, arrays in document order, equal documents give equal bytes | done | `sorted` in `json.rs`; test `canonical_json_round_trips_and_is_deterministic` in `crates/editor-blocks/tests/formats.rs` |
| FMT-03 | Canonical JSON in, with the document's registry and limits | done | `from_json`; errors `FormatError::Syntax`, `Unsupported`, `TooLarge` |
| FMT-04 | Inline content as text plus mark ranges and atoms, offsets in UTF-8 bytes | done | `inline_json`, `inline_from`, `mark_json` in `json.rs` |
| FMT-05 | A format tag of another version is refused with an error value | done | `FormatError::Unsupported`; test `hostile_input_is_refused_or_degraded_never_a_panic` |
| FMT-06 | A repeated ID, a block over a limit, a mark out of range or of unknown type is skipped, not fatal | done | `from_json` (skips on a refused `InsertBlock`); same test |
| FMT-07 | Unknown block types and inline atoms survive JSON, Markdown and back | done | Test `unknown_blocks_and_atoms_survive_every_format` |
| FMT-08 | One block and its subtree as JSON, and the first N top-level blocks as a document (the saved top) | done | `block_to_json`, `to_json_head`; used by `EditorState::save_top` in `crates/editor-gpui/src/open.rs` |
| FMT-09 | Replicated snapshot: binary export and open, lossless with history | done | `Store::export_snapshot`, `Store::open` in `crates/editor-store/src/store.rs`; test `every_primitive_matches_the_replicated_bytes` |
| FMT-10 | Updates by version: export since, import | done | `Store::version`, `export_since`, `import`; test `concurrent_edits_converge` in `crates/editor-store/tests/store.rs` |
| FMT-11 | Markdown out for tier 1 blocks: paragraph, heading, bulleted, numbered, to-do, quote, divider, code with its language | done | `to_markdown` in `crates/editor-formats/src/markdown.rs`; golden `corpus/tour.md` |
| FMT-12 | Markdown out for marks: bold, italic, strike, inline code, link, underline as `<u>`, highlight as `==` | done | `inline` in `markdown.rs` |
| FMT-13 | Markdown drops text color and a highlight's color name | done | By design (B10); the typed payload keeps them |
| FMT-14 | Blocks with no Markdown form go out as fenced blocks tagged `isonomic:` holding canonical JSON, and come back | done | `FENCE_TAG`, `write_block`; `fenced`, `embedded` in `markdown_in.rs`; test `the_new_blocks_round_trip_through_markdown_and_json` in `crates/editor-blocks/tests/tier_two.rs` |
| FMT-15 | Markdown in: any text is accepted; what is not recognized becomes paragraphs; a delimiter with no partner is literal | done | `from_markdown`, `parse_inline` in `crates/editor-formats/src/markdown_in.rs` |
| FMT-16 | Markdown in: nested lists by indent become children; to-do boxes read | done | `list_item` in `markdown_in.rs` |
| FMT-17 | Markdown round trip on canonical input is the identity | done | Test `the_tour_matches_its_golden_outputs` in `crates/editor-blocks/tests/corpus.rs`; `markdown_round_trips` |
| FMT-18 | Markdown escaping of characters that would read as syntax | done | `escape` in `markdown.rs` |
| FMT-19 | Markdown tables, images, footnotes, hard line breaks, reference links, setext headings, HTML blocks | missing | Not read; they come in as paragraphs. Tables and images wait on M3 blocks |
| FMT-20 | Inline atoms in Markdown | partial | Written as `@label` text (`inline` in `markdown.rs`); not read back as atoms outside a tagged fence |
| FMT-21 | HTML export: escaped text, lists nested, to-do boxes, code, links only for safe schemes | partial | `to_html` in `crates/editor-formats/src/html.rs`; golden `corpus/tour.html`; test `html_and_plain_text_export`. FEATURES 98 |
| FMT-22 | HTML import through an allow-list | missing | No reader. Used by paste once R5 lands |
| FMT-23 | Plain text out: one block per line, children indented | done | `to_plain_text` in `crates/editor-formats/src/plain.rs`; golden `corpus/tour.txt` |
| FMT-24 | Plain text in: one paragraph per line, nothing read as syntax, limits held | done | `from_plain_text`; tests `crates/editor-formats/tests/plain.rs` |
| FMT-25 | Import size limit (16 MiB) on every reader | partial | `from_json` checks `paste_bytes`; `from_markdown` and `from_plain_text` rely on the caller (`EditorState::paste`) and on per-block limits |
| FMT-26 | Golden files over `corpus/` for JSON, Markdown, HTML and plain text | partial | One document, `corpus/tour.*`. No fixture per block type, no hostile fixtures |
| FMT-27 | Prop schema version in the saved formats, and migration on read | missing | Schemas carry a version; the JSON and the store do not keep the version props were written at (FEATURES 8) |
| FMT-28 | Fuzz targets for every parser and for `import` | missing | B17 asks for them; none exist. One table-driven hostile test stands in |
| FMT-29 | Property test: any document survives JSON round trip; Markdown export of any document reads back without panic | missing | Only fixed samples are tested |
| FMT-30 | Importer for the reference product's JSON block format | missing | M4 |
| FMT-31 | Chunked updates over 1 MiB frames, snapshots through blobs | missing | Waits on S1 (FEATURES 19) |
| FMT-32 | Shallow snapshot with trimmed history | missing | Compaction (FEATURES 18) |
| FMT-33 | Readers and writers run off the main thread for whole documents | partial | Opening saved bytes reads in the background (`EditorState::load`); Markdown import and export run where they are called |
| FMT-34 | A published specification of the canonical format and the block manifest | missing | Open question in B18 |
