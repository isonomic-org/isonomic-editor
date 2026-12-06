# Strategy: Formats

## What it is

The forms a document takes outside the store: canonical JSON, the replicated snapshot and its updates, Markdown, HTML, plain text, and importers from other products. Formats are how a document is saved, moved, pasted, published, diffed and read by agents.

## Where we stand

Canonical JSON, the snapshot, Markdown in and out with the tagged fence, and plain text are built and round-trip over one fixture (FMT-01 to FMT-18, FMT-23, FMT-24). HTML is export only (FMT-21, FMT-22). What B17 asks of testing is thin: one corpus document, no fuzz targets, no property tests (FMT-26, FMT-28, FMT-29). Versioned props, chunking, shallow snapshots and the importer are not started (FMT-27, FMT-30 to FMT-32).

## Design

1. **Two lossless forms, each for one job.** The replicated snapshot is the record: it has history and merges. Canonical JSON is the clean view: it has no history, is readable, deterministic and diff-friendly, and is what the clipboard payload, agents (`doc.read`) and golden files use. Nothing else is promised to be lossless.
2. **Canonical means byte-equal.** Keys sorted, arrays in document order, numbers and strings written one way, no dependence on the JSON library's settings. Two equal documents serialize to equal bytes on every platform. Golden files and content hashes depend on it.
3. **Every reader is total.** A reader returns a document or an error value for any bytes. It never panics, never loops without bound, and holds every limit of B19 itself rather than trusting its caller. Today `from_json` checks the size limit and the other two readers leave it to the caller (FMT-25); the check moves into each reader.
4. **Degrade inside, refuse outside.** A wrong format tag or broken syntax refuses the whole input, since guessing would hide corruption. Inside a well-formed document, a bad block, mark or prop is skipped and the rest is read. The reader reports what it skipped so a host can say so.
5. **Unknown is kept.** A block type, mark, prop or tune the registry does not know is read, stored and written back as it came. A newer writer and an older reader can share a document without loss. Normalization leaves unknown blocks alone.
6. **Markdown is a defined mapping, with one escape hatch.** Each standard block and mark has one Markdown form. Anything else is a fenced block tagged `isonomic:` and its type, holding that block's canonical JSON. Markdown plus fences is therefore lossless for block structure; inline loss (text color, a highlight's color, atoms) is stated in the mapping table.
7. **Canonical Markdown is a fixed point.** `to_markdown(from_markdown(x)) == x` for any `x` the writer produced. The corpus test asserts it. Readers accept more than the writer emits (other bullet characters, loose lists, CRLF).
8. **Formats are headless and pure.** `editor-formats` depends only on the model. No reader fetches, resolves a link or touches a file. Images and links come out as references that `Host` resolves.
9. **HTML has two directions with different trust.** Export escapes all text and writes links only for allowed schemes. Import is an allow-list from element to block or mark; everything else gives up its text and nothing more; scripts, styles, event attributes and unknown schemes are dropped. The reader works on a token stream with a depth bound, not a browser DOM.
10. **Prop versions are written, migrations are read-side.** Each block's props are saved with the schema version they were written at. A reader runs pure migrations when props are read and never writes them back on load (B4), so two machines opening an old document make no edits. This needs the version in the model, the store and the JSON (FMT-27), and is a format change with new golden files.
11. **The format tag versions the envelope, not the blocks.** `isonomic.doc/1` changes only when the envelope changes. Block evolution is carried by prop versions and by rule 5.
12. **Large payloads move in bounded pieces.** Updates over a frame are chunked with a sequence and a total; a snapshot goes through the blob interface. Chunks are opaque to the SDK (S1).
13. **Importers are readers into fragments.** The importer for the reference product's block format maps each of its block types to ours, sends what has no match to an unknown block that keeps the source JSON, and is tested on a corpus of exported pages.
14. **The corpus is the contract.** One fixture per block type and mark, per tier, plus hostile fixtures. Each has golden JSON, Markdown, HTML and text. A format change comes with regenerated golden files in the same pull request.

## What we take from the references

See [references/formats.md](../references/formats.md).

- A table of transformers that serves import, export and typed shortcuts at once keeps the three from drifting. Our input rules and Markdown reader should share their patterns.
- Moving white space outside mark delimiters on export avoids a class of round-trip failures. Add to the writer and the fuzz corpus.
- A schema-checked JSON reader that rejects rather than repairs is the norm; we go further by degrading per block, which a document from another person needs.
- One block editor exports Markdown by way of HTML and loses custom blocks; the tagged fence is our answer and should stay.
- That editor also migrates stored props by writing under collaboration. The hazards it guards against are the reason for read-side migration.
- The replication library offers a shallow snapshot and a JSON form of updates. The first is compaction; the second is a good golden format for history tests.
- Replaying recorded editing traces is a cheap, realistic corpus for the store and the formats together.

## Order of work

1. Size limit inside every reader; a "what was skipped" report (M2).
2. Corpus: one fixture per tier 1 and built tier 2 block, hostile fixtures; goldens (M2).
3. Fuzz targets for `from_json`, `from_markdown`, `from_plain_text`, `Store::import`, `Store::open`; property tests for round trips (M2, required by M6 exit).
4. HTML reader with allow-list (M3).
5. Prop versions in model, store and JSON; migration on read (M3, before the first prop change).
6. Markdown tables and images with their blocks (M3).
7. Chunking and snapshots through blobs (M5, with S1). Shallow snapshots (M5).
8. Importer for the reference product's format (M4).
9. Publish the format and manifest specifications (M4).

## Open questions

- Which Markdown dialect do we name as the target for what the writer emits? Highlight `==` and underline `<u>` are outside the common core.
- Should canonical JSON carry a content hash or a schema list so a reader can tell what it will not understand before reading?
- Offsets in canonical JSON are UTF-8 bytes. Agents and JavaScript consumers count UTF-16 units. Do we add an option, or document the conversion?
- The licence the format specifications are published under (B18).
