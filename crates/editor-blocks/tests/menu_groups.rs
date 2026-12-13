// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The insert menu's groups: rows stay together under their headers,
//! the groups in the order of their best row.

use editor_blocks::{
    ADVANCED_GROUP, BASIC_GROUP, BlockSpec, MEDIA_GROUP, ManifestError, MenuEntry, OTHER_GROUP,
    read_manifest, search_menu, standard,
};
use editor_model::{BlockSchema, ChildPolicy, ContentKind};

/// Each run of rows under one header: the header and the titles.
fn runs(entries: &[MenuEntry]) -> Vec<(&'static str, Vec<&'static str>)> {
    let mut runs: Vec<(&'static str, Vec<&'static str>)> = Vec::new();
    for entry in entries {
        match runs.last_mut() {
            Some((header, titles)) if *header == entry.header() => titles.push(entry.title),
            _ => runs.push((entry.header(), vec![entry.title])),
        }
    }
    runs
}

#[test]
fn an_empty_query_shows_basic_then_advanced_then_media() {
    let runs = runs(&search_menu(&standard(), ""));
    let headers: Vec<_> = runs.iter().map(|(header, _)| *header).collect();
    assert_eq!(headers, [BASIC_GROUP, ADVANCED_GROUP, MEDIA_GROUP], "each header once");
    assert_eq!(runs[0].1[0], "Text");
    assert!(runs[1].1.contains(&"Code") && runs[1].1.contains(&"Table"));
    assert_eq!(runs[2].1, ["Image", "File", "Bookmark"]);
}

#[test]
fn a_query_keeps_rows_together_under_their_headers() {
    // "t" finds rows of both standard groups: no header comes twice.
    let entries = search_menu(&standard(), "t");
    let runs = runs(&entries);
    let mut headers: Vec<_> = runs.iter().map(|(header, _)| *header).collect();
    let count = headers.len();
    headers.dedup();
    assert_eq!(headers.len(), count, "a header comes once: {runs:?}");
    assert_eq!(runs[0].0, BASIC_GROUP, "the group of the best row leads: {runs:?}");
    assert_eq!(runs[0].1[0], "Text");
}

struct Poll;

impl BlockSpec for Poll {
    fn name(&self) -> &'static str {
        "acme.poll"
    }

    fn schema(&self) -> BlockSchema {
        BlockSchema::new("acme.poll", ContentKind::None, ChildPolicy::None)
    }

    fn menu(&self) -> Vec<MenuEntry> {
        vec![
            MenuEntry::new("Poll", &["vote"], "acme.poll"),
            MenuEntry::new("Quiz", &["vote"], "acme.poll").group("Forms"),
        ]
    }
}

#[test]
fn an_app_row_shows_under_its_group_or_under_other() {
    let mut specs = standard();
    specs.push(Box::new(Poll));
    let runs = runs(&search_menu(&specs, ""));
    assert!(runs.contains(&(OTHER_GROUP, vec!["Poll"])), "{runs:?}");
    assert!(runs.contains(&("Forms", vec!["Quiz"])), "{runs:?}");
    let runs = self::runs(&search_menu(&specs, "vote"));
    assert_eq!(runs, [(OTHER_GROUP, vec!["Poll"]), ("Forms", vec!["Quiz"])]);
}

fn manifest(level: u32, row: &str) -> String {
    format!(
        r#"{{"manifest":1,"api_level":{level},"type":"acme.grouped","content":"none",
        "children":"none","menu":[{row}]}}"#
    )
}

#[test]
fn a_manifest_row_names_its_group_from_level_three() {
    let spec = read_manifest(&manifest(3, r#"{"title":"Grouped","group":"Acme"}"#)).unwrap();
    assert_eq!(spec.menu()[0].header(), "Acme");
    let spec = read_manifest(&manifest(3, r#"{"title":"Plain"}"#)).unwrap();
    assert_eq!(spec.menu()[0].header(), OTHER_GROUP);

    let refused = |level, row: &str| read_manifest(&manifest(level, row)).err();
    let field = Some(ManifestError::Field("menu.group".into()));
    assert_eq!(refused(2, r#"{"title":"Early","group":"Acme"}"#), field, "needs level 3");
    assert_eq!(refused(3, r#"{"title":"Odd","group":7}"#), field);
    let long = "g".repeat(editor_blocks::MOST_TITLE_BYTES + 1);
    let limit = Some(ManifestError::Limit("menu group".into()));
    assert_eq!(refused(3, &format!(r#"{{"title":"Long","group":"{long}"}}"#)), limit);
    assert_eq!(refused(3, r#"{"title":"Empty","group":""}"#), limit);
}

struct Mixed;

impl BlockSpec for Mixed {
    fn name(&self) -> &'static str {
        "acme.mixed"
    }

    fn schema(&self) -> BlockSchema {
        BlockSchema::new("acme.mixed", ContentKind::None, ChildPolicy::None)
    }

    fn menu(&self) -> Vec<MenuEntry> {
        vec![
            MenuEntry::new("Alpha", &["zebra"], "acme.mixed").group("g1"),
            MenuEntry::new("Zebu", &[], "acme.mixed").group("g2"),
            MenuEntry::new("Gazebo", &[], "acme.mixed").group("g1"),
        ]
    }
}

#[test]
fn rows_ranked_across_groups_are_gathered_under_the_best_group_first() {
    let specs: Vec<Box<dyn BlockSpec>> = vec![Box::new(Mixed)];
    let titles: Vec<_> = search_menu(&specs, "ze").iter().map(|e| (e.header(), e.title)).collect();
    // Ranks: Zebu (title prefix, g2) first, Alpha (keyword, g1), then
    // Gazebo (substring, g1). g2 leads; g1's rows follow, best first.
    assert_eq!(titles, [("g2", "Zebu"), ("g1", "Alpha"), ("g1", "Gazebo")]);
    let titles: Vec<_> = search_menu(&specs, "").iter().map(|e| e.title).collect();
    assert_eq!(titles, ["Alpha", "Gazebo", "Zebu"], "an empty query gathers g1's rows too");
}
