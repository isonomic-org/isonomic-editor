// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fuzz targets, run on every test pass without a fuzzer: each
//! target's seeds, every input saved under `fuzz/regressions/<target>`
//! (inputs that once failed), and seeded mutations of the seeds. The
//! coverage-guided runs are in `fuzz/` (see its README).

use std::path::PathBuf;

use editor_qa::fuzz::TARGETS;
use editor_qa::{Rng, Session};

/// Mutated inputs per target and per pass.
const MUTATIONS: usize = 300;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn files(dir: PathBuf) -> Vec<Vec<u8>> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    paths.into_iter().filter(|p| p.is_file()).filter_map(|p| std::fs::read(p).ok()).collect()
}

/// Saved bytes of a small document, and the updates of an edit to it.
fn store_seeds() -> Vec<Vec<u8>> {
    let mut session = Session::new(1);
    session.type_text("Hello there");
    let saved = session.store.export_snapshot().expect("saves");
    let version = session.store.version();
    session.type_text(" and more");
    let updates = session.store.export_since(&version).expect("exports");
    vec![saved, updates, Vec::new()]
}

/// Every kind of message a sync session sends, said by a peer with
/// edits of its own.
fn sync_seeds() -> Vec<Vec<u8>> {
    let mut session = Session::new(9);
    session.type_text("From elsewhere");
    let version = session.store.version();
    let bytes = session.store.export_since(&Session::new(8).store.version()).expect("exports");
    let mut update = vec![2];
    update.extend_from_slice(&(version.len() as u32).to_le_bytes());
    update.extend_from_slice(&version);
    update.extend_from_slice(&bytes);
    let mut seeds = vec![update];
    // A version is a count of entries, then a replica and how many
    // edits of its are held, as variable-length integers.
    let most = [1, 1, 0xfe, 0xff, 0xff, 0xff, 0x0f];
    let less_than_none = [1, 1, 0xff, 0xff, 0xff, 0xff, 0x0f];
    for version in [&version[..], &most, &less_than_none] {
        seeds.extend([0, 1].map(|kind| [&[kind], version].concat()));
        let len = (version.len() as u32).to_le_bytes();
        seeds.push([&[2], &len[..], version, &bytes].concat());
    }
    seeds.push(vec![5]);
    let checkpoint = session.store.checkpoint();
    seeds.push([&[4], checkpoint.as_bytes()].concat());
    seeds
        .push([&[3], &editor_store::Presence::encode(&session.store, "Ada", 1, None)[..]].concat());
    seeds
}

/// The examples of every tool, on blocks the target's document has.
fn service_seeds() -> Vec<Vec<u8>> {
    let mut seeds = Vec::new();
    for (at, tool) in editor_service::TOOLS.iter().enumerate() {
        let schema: serde_json::Value = serde_json::from_str(tool.schema).expect("JSON");
        for example in schema["examples"].as_array().expect("has examples") {
            let args = example.to_string();
            seeds.push([&[at as u8], args.as_bytes()].concat());
            // One operation at a time too, so that each gets through.
            for operation in example["operations"].as_array().into_iter().flatten() {
                let args = format!("{{\"operations\":[{operation}]}}");
                seeds.push([&[at as u8], args.as_bytes()].concat());
            }
        }
    }
    seeds
}

/// The seeds of a target: the corpus documents for the formats, store
/// bytes for loading and updates.
fn seeds(target: &str) -> Vec<Vec<u8>> {
    let corpus = files(repo().join("corpus"));
    let mut seeds = match target {
        "load" | "update" => store_seeds(),
        "sync" => sync_seeds(),
        "service" => service_seeds(),
        "import" | "paste" => {
            // The first byte picks how the rest is read.
            let mut out = Vec::new();
            for (at, file) in corpus.iter().enumerate() {
                let mut seed = vec![at as u8];
                seed.extend_from_slice(file);
                out.push(seed);
            }
            out
        }
        _ => corpus,
    };
    for area in ["html-in", "markdown-in", "paste"] {
        if matches!(target, "html" | "markdown" | "paste") {
            seeds.extend(files(repo().join("corpus/fixtures").join(area)));
        }
    }
    seeds.extend(files(repo().join("fuzz/regressions").join(target)));
    seeds.push(Vec::new());
    seeds
}

const PIECES: &[&[u8]] = &[
    b"<",
    b">",
    b"</",
    b"<p>",
    b"<li>",
    b"<table>",
    b"<td>",
    b"<script>",
    b"&amp;",
    b"&#",
    b"\n",
    b"\r\n",
    b"- ",
    b"1. ",
    b"> ",
    b"```",
    b"|",
    b"**",
    b"_",
    b"`",
    b"[",
    b"](",
    b"\\",
    b"\"",
    b"{",
    b"}",
    b"[]",
    b":",
    b",",
    b"\x00",
    b"\xff",
    b"\xe2\x80",
    "\u{fffc}".as_bytes(),
    "e\u{301}".as_bytes(),
    b"#",
    b"    ",
    b"\t",
    b"@2026-12-09",
];

/// One mutation of `input`: a byte changed, a piece put in, a part cut
/// out or a part repeated.
fn mutate(input: &[u8], rng: &mut Rng) -> Vec<u8> {
    let mut out = input.to_vec();
    for _ in 0..1 + rng.below(4) {
        let at = rng.below(out.len() + 1);
        match rng.below(4) {
            0 if !out.is_empty() => {
                let i = rng.below(out.len());
                out[i] = rng.next_u64() as u8;
            }
            1 => {
                let piece = rng.pick(PIECES);
                out.splice(at..at, piece.iter().copied());
            }
            2 if at < out.len() => {
                let end = (at + 1 + rng.below(64)).min(out.len());
                out.drain(at..end);
            }
            _ if at < out.len() => {
                let end = (at + 1 + rng.below(64)).min(out.len());
                let part = out[at..end].to_vec();
                out.splice(at..at, part);
            }
            _ => out.push(rng.next_u64() as u8),
        }
    }
    out
}

/// Runs a target, naming the input when it fails.
fn check(name: &str, run: fn(&[u8]), input: &[u8]) {
    let ran = std::panic::catch_unwind(|| run(input));
    if ran.is_err() {
        let shown = String::from_utf8_lossy(input);
        panic!("fuzz target {name} failed on {shown:?} (bytes {input:?})");
    }
}

#[test]
fn every_target_takes_its_seeds_and_their_mutations() {
    for (name, run) in TARGETS {
        let seeds = seeds(name);
        for seed in &seeds {
            check(name, *run, seed);
        }
        let mut rng = Rng::new(0xf022 ^ name.len() as u64);
        for _ in 0..MUTATIONS {
            let seed = rng.pick(&seeds).clone();
            let input = mutate(&seed, &mut rng);
            check(name, *run, &input);
        }
    }
}
