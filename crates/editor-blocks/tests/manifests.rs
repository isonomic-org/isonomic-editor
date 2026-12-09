// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The manifest reader (B30) on the fixtures in
//! `corpus/fixtures/manifests`: each `.json` and the outcome its `.out`
//! file names, the type and what it declares or the fault. A manifest
//! that reads registers, and one over the size limit is refused.
//! `UPDATE_GOLDEN=1` writes the outcomes anew.

use std::fs;
use std::path::Path;

use editor_blocks::{BlockSpec, MOST_MANIFEST_BYTES, ManifestError, Specs, read_manifest};

fn outcome(text: &str) -> String {
    match read_manifest(text) {
        Ok(spec) => {
            let schema = spec.schema();
            let props: Vec<&str> = schema.props.iter().map(|def| def.name.as_str()).collect();
            let menu: Vec<&str> = spec.menu().iter().map(|entry| entry.title).collect();
            // A spec that reads registers.
            let registers = Specs::with(vec![Box::new(spec.clone())]).is_ok();
            format!(
                "ok {} v{} {:?} {:?} props {props:?} menu {menu:?} readable {} registers {registers}\n",
                schema.kind.as_str(),
                schema.version,
                schema.content,
                schema.children,
                spec.forms().is_some(),
            )
        }
        Err(error) => format!("error {error}\n"),
    }
}

#[test]
fn every_manifest_fixture_gives_its_outcome() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/fixtures/manifests");
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    let mut cases = 0;
    let mut failing = Vec::new();
    let mut paths: Vec<_> =
        fs::read_dir(&dir).unwrap().filter_map(Result::ok).map(|e| e.path()).collect();
    paths.sort();
    for path in paths.iter().filter(|path| path.extension().is_some_and(|ext| ext == "json")) {
        cases += 1;
        let got = outcome(&fs::read_to_string(path).unwrap());
        let expected = path.with_extension("out");
        if update {
            fs::write(&expected, &got).unwrap();
            continue;
        }
        if fs::read_to_string(&expected).ok().as_deref() != Some(got.as_str()) {
            failing.push(format!("{}: {got}", path.display()));
        }
    }
    assert!(cases >= 15, "the fixtures are there");
    assert!(failing.is_empty(), "{failing:#?}");
}

#[test]
fn a_manifest_over_the_size_limit_or_of_odd_text_is_refused() {
    let padding = " ".repeat(MOST_MANIFEST_BYTES);
    let big = format!("{{{padding}}}");
    assert!(matches!(read_manifest(&big), Err(ManifestError::Limit(_))));
    for odd in ["", "null", "1", "\"x\"", "{", "{}", "{\"manifest\": -1}", "{\"manifest\": 1.5}"] {
        assert!(read_manifest(odd).is_err(), "{odd:?}");
    }
}

#[test]
fn reading_a_manifest_again_keeps_nothing_new() {
    let text = r#"{"manifest":1,"api_level":1,"type":"acme.again","content":"none","children":"none",
        "menu":[{"title":"Again","keywords":["once"]}]}"#;
    let (a, b) = (read_manifest(text).unwrap(), read_manifest(text).unwrap());
    assert!(std::ptr::eq(a.name(), b.name()), "the same name, kept once");
    let (first, second) = (&a.menu()[0], &b.menu()[0]);
    assert!(std::ptr::eq(first.title, second.title));
    assert!(std::ptr::eq(first.keywords, second.keywords));
}
