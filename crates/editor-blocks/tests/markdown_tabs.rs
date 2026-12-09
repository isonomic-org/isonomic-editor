// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! List items indented with tabs nest as items indented with spaces.

use std::sync::Arc;

use editor_blocks::standard_registry;
use editor_formats::*;
use editor_model::*;

fn read(text: &str) -> Document {
    from_markdown(text, Arc::new(standard_registry()), &mut SeqIds::new(7))
}

/// Each block's depth, type and text, in document order.
fn outline(doc: &Document) -> Vec<(usize, String, String)> {
    doc.flat()
        .iter()
        .map(|id| {
            let block = doc.get(*id).unwrap();
            (doc.depth(*id), block.kind.to_string(), block.content.text().to_string())
        })
        .collect()
}

#[test]
fn items_indented_with_tabs_nest() {
    let tabs = read("- a\n\t- b\n\t\t- c\n\t- d");
    let spaces = read("- a\n    - b\n        - c\n    - d");
    let depths: Vec<_> = outline(&tabs).into_iter().map(|(depth, ..)| depth).collect();
    assert_eq!(depths, [1, 2, 3, 2]);
    assert_eq!(outline(&tabs), outline(&spaces));
    for (_, kind, _) in outline(&tabs) {
        assert_eq!(kind, kinds::BULLETED);
    }
}

#[test]
fn spaces_and_tabs_mixed_count_to_the_next_tab_stop() {
    // Two spaces and a tab reach column 4, as four spaces do.
    let mixed = read("1. a\n  \t2. b\n- [ ] c\n \t- [x] d");
    let depths: Vec<_> = outline(&mixed).into_iter().map(|(depth, ..)| depth).collect();
    assert_eq!(depths, [1, 2, 1, 2]);
}

#[test]
fn a_tab_indented_item_reads_back_the_same() {
    let doc = read("- a\n\t- b");
    let again = read(&to_markdown(&doc));
    assert_eq!(outline(&again), outline(&doc));
}
