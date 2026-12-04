// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tier 2 blocks built so far: callout, toggle and toggle heading,
//! and table of contents.

mod common;

use std::sync::Arc;

use common::Session;
use editor_blocks::{CALLOUT_ICON, search_menu, standard, standard_registry};
use editor_commands as cmd;
use editor_formats::*;
use editor_model::*;

/// Types `text`, then turns the block into the menu entry `title`.
fn block(s: &mut Session, title: &str, text: &str) -> BlockId {
    s.type_text(text);
    let entry = search_menu(&standard(), title).into_iter().find(|e| e.title == title).unwrap();
    let doc = s.doc();
    assert!(s.run(cmd::convert_block(&doc, &s.selection, entry.kind, &entry.props)), "{title}");
    s.selection.head().unwrap().block
}

/// Inserts a table of contents after the caret's block, from the menu.
fn contents(s: &mut Session) {
    let entry = &search_menu(&standard(), "Table of contents")[0];
    let doc = s.doc();
    let tx = cmd::insert_block(&doc, &s.selection, entry.kind, &entry.props, s.store.ids());
    assert!(s.run(tx));
}

/// A document with each new block, a toggle with a child, and a
/// table of contents.
fn sample() -> (Session, [BlockId; 3]) {
    let mut s = Session::new(1);
    let callout = block(&mut s, "Callout", "Remember this");
    s.enter();
    let toggle = block(&mut s, "Toggle list", "Details");
    s.enter();
    s.type_text("hidden inside");
    assert!(s.tab(), "nests under the toggle");
    s.enter();
    assert!(s.shift_tab());
    let heading = block(&mut s, "Toggle heading 2", "Section");
    contents(&mut s);
    s.type_text("end");
    (s, [callout, toggle, heading])
}

#[test]
fn the_new_blocks_have_their_schemas_and_defaults() {
    let registry = standard_registry();
    let kind = |name: &str| BlockKind::new(name);
    assert_eq!(registry.content(&kind(kinds::CALLOUT)), ContentKind::Inline);
    assert_eq!(registry.content(&kind(kinds::TOGGLE)), ContentKind::Inline);
    assert_eq!(registry.content(&kind(kinds::TABLE_OF_CONTENTS)), ContentKind::None);
    assert!(registry.allows_child(&kind(kinds::TOGGLE), &kind(kinds::PARAGRAPH)));
    assert!(!registry.allows_child(&kind(kinds::TABLE_OF_CONTENTS), &kind(kinds::PARAGRAPH)));
    assert_eq!(
        registry.default_prop(&kind(kinds::CALLOUT), "icon"),
        Some(&PropValue::Text(CALLOUT_ICON.into()))
    );
    assert_eq!(registry.default_prop(&kind(kinds::TOGGLE), "level"), Some(&PropValue::Int(0)));
}

#[test]
fn the_new_blocks_round_trip_through_markdown_and_json() {
    let (s, [callout, toggle, heading]) = sample();
    let doc = s.doc();
    assert!(doc.get(callout).unwrap().kind.is(kinds::CALLOUT));
    assert_eq!(doc.children(Some(toggle)).len(), 1, "the toggle holds its child");
    assert_eq!(doc.get(heading).unwrap().props.get("level"), Some(&PropValue::Int(2)));
    let registry = Arc::new(standard_registry());

    // No Markdown form: each travels as a tagged fence, children and all.
    let markdown = to_markdown(&doc);
    for kind in [kinds::CALLOUT, kinds::TOGGLE, kinds::TABLE_OF_CONTENTS] {
        assert!(markdown.contains(&format!("isonomic:{kind}")), "{markdown}");
    }
    let back = from_markdown(&markdown, registry.clone(), &mut SeqIds::new(9));
    assert_eq!(to_markdown(&back), markdown);
    let kinds_of = |doc: &Document| -> Vec<String> {
        doc.flat().iter().map(|id| doc.get(*id).unwrap().kind.as_str().to_owned()).collect()
    };
    assert_eq!(kinds_of(&back), kinds_of(&doc));

    let json = to_json_string(&doc);
    let back = from_json(&json, registry, Limits::default()).unwrap();
    assert_eq!(to_json_string(&back), json);
    // HTML and plain text have no special form for them, and do not fail.
    assert!(to_html(&doc).contains("Remember this"));
    assert!(to_plain_text(&doc).contains("hidden inside"));
}

#[test]
fn a_table_of_contents_is_followed_by_text_and_lists_the_headings() {
    let (s, [_, _, heading]) = sample();
    let doc = s.doc();
    let order = doc.flat();
    let at = order
        .iter()
        .position(|id| doc.get(*id).unwrap().kind.is(kinds::TABLE_OF_CONTENTS))
        .expect("inserted");
    let after = doc.get(order[at + 1]).unwrap();
    assert!(after.content.has_text(), "the caret has somewhere to go after it");

    let outline = cmd::outline(&doc);
    assert_eq!(
        outline,
        [cmd::OutlineEntry { block: heading, level: 2, text: "Section".into() }],
        "a plain toggle is not a heading"
    );
}

#[test]
fn the_outline_lists_headings_in_order_with_their_levels() {
    let mut s = Session::new(1);
    s.type_text("# One");
    s.enter();
    s.type_text("### Three");
    s.enter();
    s.type_text("## ");
    s.enter();
    s.type_text("text");
    let outline = cmd::outline(&s.doc());
    let got: Vec<(u8, &str)> = outline.iter().map(|e| (e.level, e.text.as_str())).collect();
    assert_eq!(got, [(1, "One"), (3, "Three")], "an empty heading is left out");
}

#[test]
fn set_prop_takes_only_a_declared_property_of_its_type() {
    let mut s = Session::new(1);
    s.type_text("``` ");
    let code = s.block(0);
    assert!(s.doc().get(code).unwrap().kind.is(kinds::CODE), "{}", s.markdown());
    let text = |value: &str| PropValue::Text(value.to_owned());
    let doc = s.doc();
    assert!(cmd::set_prop(&doc, code, "language", text("")).is_none(), "the default already");
    assert!(cmd::set_prop(&doc, code, "language", PropValue::Int(1)).is_none(), "another type");
    assert!(cmd::set_prop(&doc, code, "colour", text("red")).is_none(), "not declared");
    let missing = BlockId(u128::MAX);
    assert!(cmd::set_prop(&doc, missing, "language", text("rust")).is_none());

    assert!(s.run(cmd::set_prop(&doc, code, "language", text("rust"))));
    assert_eq!(s.doc().get(code).unwrap().props.get("language"), Some(&text("rust")));
    assert!(cmd::set_prop(&s.doc(), code, "language", text("rust")).is_none(), "no change");
    assert!(s.undo());
    let back = s.doc().get(code).unwrap().props.get("language").cloned();
    assert_ne!(back, Some(text("rust")));
}
