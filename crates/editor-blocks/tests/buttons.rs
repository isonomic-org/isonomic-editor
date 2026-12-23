// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Button blocks (B52): putting one in, its limits, and how it is
//! written.

mod common;

use std::collections::BTreeMap;
use std::sync::Arc;

use common::Session;
use editor_blocks::standard_registry;
use editor_commands as cmd;
use editor_formats::{
    FormSet, MarkdownMode, from_json, from_markdown, to_html, to_json_string, to_markdown,
    to_markdown_with, to_plain_text,
};
use editor_model::button::*;
use editor_model::*;

fn sample() -> ActionButton {
    let args = BTreeMap::from([("to".to_owned(), PropValue::List(vec![PropValue::Int(3)]))]);
    ActionButton::new("Close <it> *now*", "acme.close").args(PropValue::Map(args))
}

fn insert(s: &mut Session, button: &ActionButton) -> bool {
    let doc = s.doc();
    let tx = cmd::insert_button(&doc, &s.selection, button, s.store.ids());
    s.run(tx)
}

fn buttons(doc: &Document) -> Vec<ActionButton> {
    doc.flat().into_iter().filter_map(|id| ActionButton::of(doc.block_ref(id)?)).collect()
}

#[test]
fn a_button_is_put_in_and_kept_whole_by_the_lossless_forms() {
    let mut s = Session::new(1);
    assert!(insert(&mut s, &sample()));
    assert_eq!(buttons(&s.doc()), [sample()]);
    let registry = Arc::new(standard_registry());
    let json = from_json(&to_json_string(&s.doc()), registry.clone(), Limits::default()).unwrap();
    assert_eq!(buttons(&json), [sample()]);
    let read = from_markdown(&to_markdown(&s.doc()), registry, &mut SeqIds::new(90));
    assert_eq!(buttons(&read), [sample()]);
    s.undo();
    assert!(buttons(&s.doc()).is_empty());
}

#[test]
fn readable_forms_write_the_label_alone() {
    let mut s = Session::new(1);
    assert!(insert(&mut s, &sample()));
    let doc = s.doc();
    assert_eq!(to_plain_text(&doc).trim(), "Close <it> *now*");
    let html = to_html(&doc);
    assert!(html.contains("<p data-block-type=\"button\">Close &lt;it&gt; *now*</p>"), "{html}");
    let markdown = to_markdown_with(&doc, MarkdownMode::Readable, &FormSet::default());
    assert!(markdown.starts_with("Close"), "{markdown}");
    for text in [html, markdown] {
        assert!(!text.contains("acme"), "{text}");
    }
}

#[test]
fn what_does_not_fit_is_refused_or_cut() {
    let mut s = Session::new(1);
    for action in ["", "Not a name", "a.B"] {
        assert!(!insert(&mut s, &ActionButton::new("Go", action)));
    }
    let long = PropValue::Text("x".repeat(cmd::MOST_ARGS_BYTES + 1));
    assert!(!insert(&mut s, &ActionButton::new("Go", "go").args(long)));
    assert!(insert(&mut s, &ActionButton::new("é".repeat(MOST_LABEL_BYTES), "go")));
    let label = &buttons(&s.doc())[0].label;
    assert_eq!(label.len(), MOST_LABEL_BYTES);
}
