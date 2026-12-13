// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The page-link picker's commands: where `[[` opens it, what its query
//! is, and what a choice replaces; and the `@` trigger they share their
//! reading with.

mod common;

use common::Session;
use editor_commands as cmd;
use editor_model::{MarkKind, Position, Selection};

/// A session with `text` typed in its first block, caret at the end.
fn typed(text: &str) -> Session {
    let mut s = Session::new(1);
    s.type_text(text);
    s
}

fn trigger(s: &Session) -> Option<usize> {
    cmd::page_link_trigger(&s.doc(), &s.selection).map(|at| at.offset)
}

#[test]
fn two_brackets_open_it_at_the_start_or_after_white_space() {
    assert_eq!(trigger(&typed("[[")), Some(0));
    assert_eq!(trigger(&typed("See [[")), Some(4));
    assert_eq!(trigger(&typed("é ü [[")), Some("é ü ".len()), "offsets are bytes");
    assert_eq!(trigger(&typed("a[[")), None, "against a letter");
    assert_eq!(trigger(&typed("[[[")), None, "a third bracket");
    assert_eq!(trigger(&typed("ü[[")), None);
    assert_eq!(trigger(&typed("[")), None);
}

#[test]
fn not_in_code() {
    let mut s = typed("x [[");
    let block = s.block(0);
    let doc = s.doc();
    let all = Selection::range(block, 0, 4);
    assert!(s.run(cmd::toggle_mark(&doc, &all, MarkKind::Code, None)));
    s.selection = Selection::caret(block, 3);
    assert_eq!(trigger(&s), None, "inside a code span");
}

#[test]
fn the_query_is_what_follows_less_a_closing_pair() {
    let query = |text: &str| {
        let s = typed(text);
        cmd::page_link_query(&s.doc(), &s.selection, Position::new(s.block(0), 0))
    };
    assert_eq!(query("[[").as_deref(), Some(""));
    assert_eq!(query("[[Road").as_deref(), Some("Road"));
    assert_eq!(query("[[Road]]").as_deref(), Some("Road"));
    assert_eq!(query("[[]]").as_deref(), Some(""));
    assert_eq!(query("[[Road]").as_deref(), Some("Road]"), "one bracket is part of it");
    assert_eq!(query("[[a]]]").as_deref(), Some("a]"), "only the last pair closes it");
    assert_eq!(query("x").as_deref(), None, "no trigger there");
    let long = format!("[[{}", "q".repeat(41));
    assert_eq!(query(&long), None, "too long");

    // The caret before the trigger's end closes it.
    let mut s = typed("[[Road");
    let block = s.block(0);
    s.selection = Selection::caret(block, 1);
    assert_eq!(cmd::page_link_query(&s.doc(), &s.selection, Position::new(block, 0)), None);
}

#[test]
fn a_choice_replaces_the_brackets_and_the_query_with_the_page() {
    for text in ["See [[Ro", "See [[Road]]"] {
        let mut s = typed(text);
        let from = Position::new(s.block(0), 4);
        let atom = cmd::mention_atom("page", "p1", "Roadmap");
        let doc = s.doc();
        assert!(s.run(cmd::insert_page_link(&doc, &s.selection, from, atom)));
        assert_eq!(s.markdown(), "See @Roadmap\n", "{text}");
        assert!(s.undo());
        assert_eq!(s.text(0), text, "one undo step");
    }
    // Not after a mention's `@`: the brackets must be there.
    let s = typed("See @Ro");
    let from = Position::new(s.block(0), 4);
    let atom = cmd::mention_atom("page", "p1", "Roadmap");
    assert_eq!(cmd::insert_page_link(&s.doc(), &s.selection, from, atom), None);
}

#[test]
fn the_at_sign_still_opens_where_it_did() {
    let at = |text: &str| {
        let s = typed(text);
        cmd::mention_trigger(&s.doc(), &s.selection).map(|at| at.offset)
    };
    assert_eq!(at("@"), Some(0));
    assert_eq!(at("é @"), Some("é ".len()));
    assert_eq!(at("a@"), None);
    assert_eq!(at("é@"), None);
    let s = typed("é @Ada");
    let from = Position::new(s.block(0), "é ".len());
    assert_eq!(cmd::mention_query(&s.doc(), &s.selection, from).as_deref(), Some("Ada"));
}
