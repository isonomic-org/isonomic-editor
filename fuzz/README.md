# Fuzz targets

Seven targets over the headless crates, each a function in
`tests/support/fuzz.rs` (crate `editor-qa`) that takes any bytes:

| Target | What it feeds | What must hold |
|---|---|---|
| `load` | saved bytes to `Store::open_with_limits` | no panic; what opens saves and reopens the same; an edit after opening is safe |
| `sync` | a message from a hostile peer, on a channel two honest replicas share | the document stays valid, and the two end the same |
| `service` | a tool call, its first byte picking the tool | the document stays valid, a refusal changes nothing, and the update brings another replica to the same document |
| `update` | an update from another replica, into a document with text | the document stays valid, and so does undo |
| `markdown` | text to the Markdown reader | what is read is valid; what it writes reads again |
| `html` | text to the HTML reader, the export and the sanitizer | what is read is valid and holds only safe links; the export reads again; sanitized HTML holds no script |
| `json` | text to the canonical JSON reader | what is read is valid; what it writes reads again |
| `import` | the first byte picks a format, the rest is the export | what is imported is valid, the limits included |
| `paste` | the first byte picks a reader and where the caret is, the rest is pasted | the document stays valid, and so does undo |

## Every test pass

`cargo test -p editor-qa --test fuzz` runs every target on its seeds (the
corpus, the fixture folders, saved bytes and updates), on every input
saved under `fuzz/regressions/<target>/`, and on 300 seeded mutations of
the seeds. It needs no fuzzer and runs in CI with the other tests.

## Coverage-guided runs

This folder is a crate of its own, outside the workspace, for
`cargo fuzz` on a nightly toolchain:

```sh
cargo install cargo-fuzz
cd fuzz
cargo +nightly fuzz run html -- -max_total_time=600
```

Its corpus and artifacts stay local (`.gitignore`). When a run finds a
failing input, copy it to `fuzz/regressions/<target>/`, fix the defect,
and keep the file: the test pass then runs it every time.
