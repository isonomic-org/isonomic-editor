// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The manifest reader (B30) on the fixtures in
//! `corpus/fixtures/manifests`: each `.json` and the outcome its `.out`
//! file names, the type and what it declares or the fault. A manifest
//! that reads registers, and one over the size limit is refused. A
//! declared type takes the tunes its manifest names.
//! `UPDATE_GOLDEN=1` writes the outcomes anew.

use std::fs;
use std::path::Path;

use editor_blocks::{
    BlockSpec, MOST_MANIFEST_BYTES, MOST_ONLY_TUNES, ManifestError, Specs, read_manifest,
};
use editor_model::{BlockKind, TunePolicy};

fn outcome(text: &str) -> String {
    match read_manifest(text) {
        Ok(spec) => {
            let schema = spec.schema();
            let props: Vec<&str> = schema.props.iter().map(|def| def.name.as_str()).collect();
            let menu: Vec<&str> = spec.menu().iter().map(|entry| entry.title).collect();
            // A spec that reads registers.
            let registers = Specs::with(vec![Box::new(spec.clone())]).is_ok();
            // Shown only when it is not the default, all.
            let tunes = match &schema.tunes {
                TunePolicy::All => String::new(),
                tunes => format!(" tunes {tunes:?}"),
            };
            format!(
                "ok {} v{} {:?} {:?} props {props:?} menu {menu:?} readable {} registers {registers}{tunes}\n",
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

fn with_tunes(tunes: &str) -> String {
    format!(
        r#"{{"manifest":1,"api_level":2,"type":"acme.tuned","content":"inline","children":"none",
        "tunes":{tunes}}}"#
    )
}

#[test]
fn the_tunes_of_a_manifest_are_read_in_each_form() {
    let policy = |tunes: &str| read_manifest(&with_tunes(tunes)).map(|spec| spec.schema().tunes);
    assert_eq!(policy(r#""all""#), Ok(TunePolicy::All));
    assert_eq!(policy(r#""none""#), Ok(TunePolicy::None));
    assert_eq!(policy("[]"), Ok(TunePolicy::Only(Vec::new())));
    let only = TunePolicy::Only(vec!["align".into(), "acme.status".into()]);
    assert_eq!(policy(r#"["align","acme.status"]"#), Ok(only));
    // Left out, a type takes every tune, as one made in code does.
    let bare =
        r#"{"manifest":1,"api_level":2,"type":"acme.tuned","content":"inline","children":"none"}"#;
    assert_eq!(read_manifest(bare).unwrap().schema().tunes, TunePolicy::All);
}

#[test]
fn tunes_of_the_wrong_shape_misnamed_repeated_or_too_many_are_refused() {
    let refused = |tunes: &str| read_manifest(&with_tunes(tunes)).err();
    let field = Some(ManifestError::Field("tunes".into()));
    for shape in [r#""some""#, r#""All""#, "null", "true", "{}", r#"["align",3]"#, "[[]]"] {
        assert_eq!(refused(shape), field, "{shape}");
    }
    let tune = |name: &str| Some(ManifestError::Tune(name.into()));
    assert_eq!(refused(r#"["Bad Name"]"#), tune("Bad Name"));
    assert_eq!(refused(r#"[""]"#), tune(""));
    let long = format!("acme.{}", "x".repeat(64));
    assert_eq!(refused(&format!("[{long:?}]")), tune(&long));
    assert_eq!(refused(r#"["background","align","background"]"#), tune("background"));
    let names = |count| (0..count).map(|n| format!("\"acme.t{n}\"")).collect::<Vec<_>>().join(",");
    assert!(refused(&format!("[{}]", names(MOST_ONLY_TUNES))).is_none(), "the limit itself reads");
    let over = refused(&format!("[{}]", names(MOST_ONLY_TUNES + 1)));
    assert_eq!(over, Some(ManifestError::Limit("tunes".into())));
    // `tunes` came with API level 2: a manifest at level 1 that uses it
    // would not read on every editor of level 1.
    let level_one = with_tunes(r#"["align"]"#).replace(r#""api_level":2"#, r#""api_level":1"#);
    assert_eq!(read_manifest(&level_one).err(), field);
}

#[test]
fn a_declared_type_takes_only_the_tunes_its_manifest_names() {
    let spec = read_manifest(&with_tunes(r#"["background"]"#)).unwrap();
    let registry = Specs::with(vec![Box::new(spec)]).unwrap().registry();
    let kind = BlockKind::new("acme.tuned");
    assert!(registry.takes_tune(&kind, "background"));
    assert!(!registry.takes_tune(&kind, "align"));
    let shown: Vec<&str> = registry.tunes_of(&kind).map(|tune| tune.name()).collect();
    assert_eq!(shown, ["background"]);
    let none = read_manifest(&with_tunes(r#""none""#)).unwrap();
    let registry = Specs::with(vec![Box::new(none)]).unwrap().registry();
    assert_eq!(registry.tunes_of(&kind).count(), 0);
}
