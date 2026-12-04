// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Valued marks: the one value a selection shares, and highlights that
//! keep a color of their own.

mod common;

use common::Session;
use editor_commands as cmd;
use editor_model::*;

fn marks_at(s: &Session, id: BlockId, at: usize) -> Marks {
    match &s.doc().get(id).unwrap().content {
        Content::Inline(text) => text.marks_at(at),
        _ => Marks::default(),
    }
}

fn color(s: &mut Session, id: BlockId, range: std::ops::Range<usize>, name: &str) {
    s.selection = Selection::range(id, range.start, range.end);
    let doc = s.doc();
    assert!(s.run(cmd::set_color(&doc, &s.selection, Some(name))));
}

#[test]
fn a_selection_shares_a_value_only_when_all_of_it_has_that_value() {
    let mut s = Session::new(1);
    s.type_text("alpha beta");
    let id = s.block(0);
    color(&mut s, id, 0..10, "red");
    let all = Selection::range(id, 0, 10);
    assert_eq!(cmd::selection_value(&s.doc(), &all, MarkKind::Color).as_deref(), Some("red"));

    // Two colors: none is shared, though all of it has a color.
    color(&mut s, id, 6..10, "blue");
    assert!(cmd::selection_has(&s.doc(), &all, MarkKind::Color));
    assert_eq!(cmd::selection_value(&s.doc(), &all, MarkKind::Color), None);
    let part = Selection::range(id, 6, 10);
    assert_eq!(cmd::selection_value(&s.doc(), &part, MarkKind::Color).as_deref(), Some("blue"));

    // A color on only part of it: none either. A caret has none.
    color(&mut s, id, 0..10, "red");
    s.selection = Selection::range(id, 0, 3);
    let doc = s.doc();
    assert!(s.run(cmd::set_color(&doc, &s.selection, None)));
    assert_eq!(cmd::selection_value(&s.doc(), &all, MarkKind::Color), None);
    let caret = Selection::caret(id, 5);
    assert_eq!(cmd::selection_value(&s.doc(), &caret, MarkKind::Color), None);
}

#[test]
fn a_highlight_keeps_the_named_colors_it_finds() {
    let mut s = Session::new(1);
    s.type_text("alpha beta");
    let id = s.block(0);
    s.selection = Selection::range(id, 0, 5);
    let doc = s.doc();
    let yellow = cmd::toggle_mark(&doc, &s.selection, MarkKind::Highlight, Some("yellow"));
    assert!(s.run(yellow));

    // Highlighting all of it fills the rest in the default color and
    // leaves the yellow alone.
    s.selection = Selection::range(id, 0, 10);
    let doc = s.doc();
    assert!(s.run(cmd::toggle_highlight(&doc, &s.selection, DEFAULT_HIGHLIGHT)));
    assert_eq!(marks_at(&s, id, 2).highlight.as_deref(), Some("yellow"));
    assert_eq!(marks_at(&s, id, 7).highlight.as_deref(), Some(DEFAULT_HIGHLIGHT));

    // Once all of it is highlighted, a second press takes every
    // highlight away, and undo brings both colors back.
    let doc = s.doc();
    assert!(s.run(cmd::toggle_highlight(&doc, &s.selection, DEFAULT_HIGHLIGHT)));
    assert_eq!(marks_at(&s, id, 2).highlight, None);
    assert_eq!(marks_at(&s, id, 7).highlight, None);
    assert!(s.undo());
    assert_eq!(marks_at(&s, id, 2).highlight.as_deref(), Some("yellow"));
    assert_eq!(marks_at(&s, id, 7).highlight.as_deref(), Some(DEFAULT_HIGHLIGHT));

    // Nothing to highlight at a caret or across a divider.
    let doc = s.doc();
    assert!(cmd::toggle_highlight(&doc, &Selection::caret(id, 3), DEFAULT_HIGHLIGHT).is_none());
}
