// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Input rules: which typed prefixes fire, where, and what they leave.

mod common;

use std::sync::Arc;

use common::{Session, sync};
use editor_blocks::{normalizer, standard_registry};
use editor_commands as cmd;
use editor_model::*;
use editor_store::Store;

/// A prefix, the block it makes and a property it sets.
type Case = (&'static str, &'static str, Option<(&'static str, PropValue)>);

fn kind(s: &Session, index: usize) -> String {
    let doc = s.doc();
    doc.get(doc.flat()[index]).unwrap().kind.as_str().to_owned()
}

fn prop(s: &Session, index: usize, key: &str) -> Option<PropValue> {
    let doc = s.doc();
    doc.get(doc.flat()[index]).unwrap().props.get(key).cloned()
}

#[test]
fn each_trigger_makes_its_block_and_removes_the_prefix() {
    let cases: [Case; 11] = [
        ("# ", kinds::HEADING, Some(("level", PropValue::Int(1)))),
        ("## ", kinds::HEADING, Some(("level", PropValue::Int(2)))),
        ("### ", kinds::HEADING, Some(("level", PropValue::Int(3)))),
        ("- ", kinds::BULLETED, None),
        ("* ", kinds::BULLETED, None),
        ("1. ", kinds::NUMBERED, None),
        ("[] ", kinds::TODO, Some(("checked", PropValue::Bool(false)))),
        ("[ ] ", kinds::TODO, Some(("checked", PropValue::Bool(false)))),
        ("[x] ", kinds::TODO, Some(("checked", PropValue::Bool(true)))),
        ("> ", kinds::QUOTE, None),
        ("```", kinds::CODE, None),
    ];
    for (prefix, expected, expected_prop) in cases {
        let mut s = Session::new(1);
        s.type_text(prefix);
        let id = s.block(0);
        assert_eq!(kind(&s, 0), expected, "{prefix:?}");
        assert_eq!(s.text(0), "", "{prefix:?} is removed");
        assert_eq!(s.selection, Selection::caret(id, 0), "{prefix:?}");
        assert_eq!(s.doc().len(), 1, "{prefix:?}");
        if let Some((key, value)) = expected_prop {
            assert_eq!(prop(&s, 0, key), Some(value), "{prefix:?}");
        }
        s.type_text("x");
        assert_eq!(s.text(0), "x", "{prefix:?}");
    }
}

#[test]
fn near_misses_stay_text() {
    for typed in [
        "#",
        "#x",
        "#### ",
        " # ",
        "x# ",
        "-",
        "-- ",
        "+ ",
        "2. ",
        "1.",
        "1) ",
        "[]",
        "[X] ",
        "[  ] ",
        ">",
        ">> ",
        "``",
        "`` `",
        "--",
        "-- -",
        "é# ",
        "é- ",
        "\u{ff03} ",
        "#\u{a0}",
        "\u{200b}# ",
        "👩‍👩‍👧- ",
        "e\u{301}> ",
        "１. ",
    ] {
        let mut s = Session::new(1);
        s.type_text(typed);
        assert_eq!(kind(&s, 0), kinds::PARAGRAPH, "{typed:?}");
        assert_eq!(s.text(0), typed, "{typed:?}");
        assert_eq!(s.doc().len(), 1, "{typed:?}");
    }
}

#[test]
fn a_prefix_typed_before_existing_text_keeps_the_text() {
    let mut s = Session::new(1);
    s.type_text("Żółć 👩‍👩‍👧 e\u{301}");
    let id = s.block(0);
    s.selection = Selection::caret(id, 0);
    s.type_text("## ");
    assert_eq!(kind(&s, 0), kinds::HEADING);
    assert_eq!(prop(&s, 0, "level"), Some(PropValue::Int(2)));
    assert_eq!(s.text(0), "Żółć 👩‍👩‍👧 e\u{301}");
    assert_eq!(s.selection, Selection::caret(id, 0));

    // A divider needs the block to hold nothing else; code takes the rest.
    let mut s = Session::new(1);
    s.type_text("rest");
    s.selection = Selection::caret(s.block(0), 0);
    s.type_text("---");
    assert_eq!((kind(&s, 0).as_str(), s.text(0).as_str()), (kinds::PARAGRAPH, "---rest"));
    s.selection = Selection::caret(s.block(0), 0);
    s.type_text("```");
    assert_eq!((kind(&s, 0).as_str(), s.text(0).as_str()), (kinds::CODE, "---rest"));
}

#[test]
fn a_prefix_away_from_the_start_or_under_a_selection_does_not_fire() {
    let mut s = Session::new(1);
    s.type_text("ab");
    let id = s.block(0);
    // "a# b": the prefix is in the text but not at its start.
    s.selection = Selection::caret(id, 1);
    s.type_text("# ");
    assert_eq!((kind(&s, 0).as_str(), s.text(0).as_str()), (kinds::PARAGRAPH, "a# b"));

    let mut s = Session::new(1);
    s.type_text("#");
    let id = s.block(0);
    let doc = s.doc();
    s.run(cmd::insert_text(&doc, &s.selection, " ", None));
    assert_eq!(s.text(0), "# ");
    let doc = s.doc();
    let ids = s.store.ids();
    // The caret must sit right after the prefix.
    for offset in [0, 1] {
        assert!(cmd::input_rule(&doc, &Selection::caret(id, offset), ids).is_none());
    }
    let range = Selection::Text { anchor: Position::new(id, 0), head: Position::new(id, 2) };
    assert!(cmd::input_rule(&doc, &range, ids).is_none(), "a range is not a caret");
    assert!(cmd::input_rule(&doc, &Selection::Blocks(vec![id]), ids).is_none());
    assert!(cmd::input_rule(&doc, &Selection::caret(id, 3), ids).is_none(), "past the end");
    assert!(cmd::input_rule(&doc, &Selection::caret(id, usize::MAX), ids).is_none());
    assert!(cmd::input_rule(&doc, &Selection::caret(BlockId(u128::MAX), 2), ids).is_none());
    assert!(cmd::input_rule(&doc, &Selection::caret(id, 2), ids).is_some());
}

#[test]
fn a_caret_inside_a_character_fires_nothing() {
    let mut s = Session::new(1);
    s.type_text("é ");
    let id = s.block(0);
    let doc = s.doc();
    for offset in 0..=4 {
        assert!(cmd::input_rule(&doc, &Selection::caret(id, offset), s.store.ids()).is_none());
    }
}

#[test]
fn rules_fire_only_in_a_paragraph() {
    for (first, kind_of) in [("# ", kinds::HEADING), ("> ", kinds::QUOTE), ("```", kinds::CODE)] {
        for typed in ["# ", "## ", "- ", "1. ", "[] ", "> ", "```", "---"] {
            let mut s = Session::new(1);
            s.type_text(first);
            s.type_text(typed);
            assert_eq!(kind(&s, 0), kind_of, "{typed:?} in {kind_of}");
            assert_eq!(s.text(0), typed, "{typed:?} in {kind_of}");
            assert_eq!(s.doc().len(), 1);
        }
    }
    // A heading keeps its level when another heading prefix is typed.
    let mut s = Session::new(1);
    s.type_text("# ");
    s.type_text("### ");
    assert_eq!(prop(&s, 0, "level"), Some(PropValue::Int(1)));
}

#[test]
fn a_list_item_turns_only_into_another_kind_of_list_item() {
    let lists = [("- ", kinds::BULLETED), ("1. ", kinds::NUMBERED), ("[] ", kinds::TODO)];
    for (first, from) in lists {
        for (typed, to) in lists {
            let mut s = Session::new(1);
            s.type_text(first);
            s.type_text(typed);
            assert_eq!(kind(&s, 0), to, "{typed:?} in {from}");
            let left = if from == to { typed } else { "" };
            assert_eq!(s.text(0), left, "{typed:?} in {from}");
        }
        for typed in ["# ", "> ", "```", "---"] {
            let mut s = Session::new(1);
            s.type_text(first);
            s.type_text(typed);
            assert_eq!(kind(&s, 0), from, "{typed:?} in {from}");
            assert_eq!(s.text(0), typed);
            assert_eq!(s.doc().len(), 1);
        }
    }
    // A checked prefix in a to-do is text: it does not check the box.
    let mut s = Session::new(1);
    s.type_text("[] ");
    s.type_text("[x] ");
    assert_eq!(prop(&s, 0, "checked"), Some(PropValue::Bool(false)));
    assert_eq!(s.text(0), "[x] ");
}

#[test]
fn a_list_item_keeps_its_children_when_it_changes_kind() {
    let mut s = Session::new(1);
    s.type_text("- parent");
    s.enter();
    s.tab();
    s.type_text("child");
    let (parent, child) = (s.block(0), s.block(1));
    s.selection = Selection::caret(parent, 0);
    s.type_text("1. ");
    assert_eq!((kind(&s, 0).as_str(), s.text(0).as_str()), (kinds::NUMBERED, "parent"));
    assert_eq!((kind(&s, 1).as_str(), s.text(1).as_str()), (kinds::BULLETED, "child"));
    assert_eq!(s.doc().parent(child), Some(parent));
}

#[test]
fn a_rule_is_one_undo_step_and_redo_brings_it_back() {
    for (prefix, made) in [
        ("# ", kinds::HEADING),
        ("[x] ", kinds::TODO),
        ("```", kinds::CODE),
        ("---", kinds::DIVIDER),
    ] {
        let mut s = Session::new(1);
        s.type_text("before");
        s.enter();
        s.type_text(prefix);
        let id = s.block(1);
        let after = s.markdown();
        assert_eq!(kind(&s, 1), made, "{prefix:?}");
        let props = s.doc().get(id).unwrap().props.clone();
        let count = s.doc().len();

        assert!(s.undo());
        assert_eq!(kind(&s, 1), kinds::PARAGRAPH, "{prefix:?}");
        assert_eq!(s.text(1), prefix, "one undo leaves the typed prefix");
        assert_eq!(s.doc().len(), 2, "{prefix:?}");
        assert!(s.doc().get(id).unwrap().props.is_empty(), "{prefix:?}");
        assert_eq!(s.selection, Selection::caret(id, prefix.len()), "{prefix:?}");

        assert!(s.redo());
        assert_eq!(s.markdown(), after, "{prefix:?}");
        assert_eq!(s.doc().get(id).unwrap().props, props, "{prefix:?}");
        assert_eq!(s.doc().len(), count, "{prefix:?}");

        // After undoing, more typing does not fire the rule again.
        assert!(s.undo());
        s.type_text("x");
        assert_eq!(kind(&s, 1), kinds::PARAGRAPH, "{prefix:?}");
        assert_eq!(s.text(1), format!("{prefix}x"));
    }
}

#[test]
fn a_divider_rule_moves_the_caret_to_a_new_paragraph_after_it() {
    let mut s = Session::new(1);
    s.type_text("above");
    s.enter();
    s.enter();
    s.type_text("below");
    s.selection = Selection::caret(s.block(1), 0);
    s.type_text("---");
    assert_eq!(s.markdown(), "above\n\n---\n\n&nbsp;\n\nbelow\n");
    let fresh = s.block(2);
    assert_eq!(s.selection, Selection::caret(fresh, 0));
    assert_eq!(kind(&s, 2), kinds::PARAGRAPH);
    s.type_text("---");
    assert_eq!(s.markdown(), "above\n\n---\n\n---\n\n&nbsp;\n\nbelow\n");
    assert_eq!(s.doc().len(), 5);
}

#[test]
fn a_divider_rule_in_a_nested_paragraph_stays_valid() {
    let mut s = Session::new(1);
    s.type_text("- item");
    s.enter();
    s.tab();
    let doc = s.doc();
    let nested = s.block(1);
    assert!(s.run(cmd::convert_block(
        &doc,
        &Selection::caret(nested, 0),
        kinds::PARAGRAPH,
        &Props::new()
    )));
    s.selection = Selection::caret(nested, 0);
    s.type_text("---");
    let doc = s.doc();
    assert!(doc.get(nested).unwrap().kind.is(kinds::DIVIDER));
    let head = s.selection.head().unwrap();
    assert!(doc.get(head.block).unwrap().kind.is(kinds::PARAGRAPH));
    assert_eq!(doc.parent(head.block), doc.parent(nested), "the caret follows the divider");
    assert!(doc.get(*doc.root().last().unwrap()).unwrap().content.has_text());
}

#[test]
fn a_rule_that_makes_a_childless_block_lifts_the_children_out() {
    for (prefix, to) in [("# ", kinds::HEADING), ("```", kinds::CODE), ("---", kinds::DIVIDER)] {
        let mut s = Session::new(1);
        s.type_text("x");
        s.enter();
        s.type_text("child");
        assert!(s.tab());
        let (parent, child) = (s.block(0), s.block(1));
        assert_eq!(s.doc().parent(child), Some(parent));
        s.selection = Selection::caret(parent, 1);
        assert!(s.backspace());
        s.type_text(prefix);
        let doc = s.doc();
        assert!(doc.get(parent).unwrap().kind.is(to), "{prefix:?}");
        assert_eq!(doc.parent(child), None, "{prefix:?}: {}", s.markdown());
        assert_eq!(doc.get(child).unwrap().content.text(), "child");
        assert!(doc.index_in_parent(child) > doc.index_in_parent(parent));
        // One undo puts the child back under its parent.
        assert!(s.undo());
        let doc = s.doc();
        assert_eq!(doc.parent(child), Some(parent), "{prefix:?}");
        assert_eq!(doc.get(parent).unwrap().content.text(), prefix);
        assert_eq!(doc.len(), 2, "{prefix:?}");
    }
}

#[test]
fn a_code_rule_drops_marks_and_undo_restores_them() {
    let mut s = Session::new(1);
    s.type_text("bold plain");
    let id = s.block(0);
    let word = Selection::Text { anchor: Position::new(id, 0), head: Position::new(id, 4) };
    let doc = s.doc();
    assert!(s.run(cmd::toggle_mark(&doc, &word, MarkKind::Bold, None)));
    let before = s.markdown();
    assert_eq!(before, "**bold** plain\n");
    s.selection = Selection::caret(id, 0);
    s.type_text("```");
    assert_eq!(s.markdown(), "```\nbold plain\n```\n");
    assert!(s.undo());
    assert_eq!(s.text(0), "```bold plain");
    assert!(s.undo());
    assert_eq!(s.markdown(), before);
}

#[test]
fn a_rule_that_does_not_fit_the_limits_leaves_the_text() {
    let session = |limits: Limits| {
        let mut store = Store::with_limits(Arc::new(standard_registry()), 1, limits);
        store.set_normalizer(normalizer());
        let first = store.ids().next_id();
        let block = BlockDraft::new(first, kinds::PARAGRAPH);
        let tx =
            Transaction::new(Intent::Command).op(Op::InsertBlock { parent: None, index: 0, block });
        store.apply(&tx, None).unwrap();
        Session { store, selection: Selection::caret(first, 0) }
    };
    // No room for the paragraph that follows a divider.
    let mut s = session(Limits { blocks: 1, ..Limits::default() });
    s.type_text("---");
    assert_eq!((kind(&s, 0).as_str(), s.text(0).as_str()), (kinds::PARAGRAPH, "---"));
    assert_eq!(s.doc().len(), 1);
    s.type_text("x");
    assert_eq!(s.text(0), "---x");

    // No room for a property: a heading is not made, a list is.
    let mut s = session(Limits { props: 0, ..Limits::default() });
    s.type_text("# ");
    assert_eq!((kind(&s, 0).as_str(), s.text(0).as_str()), (kinds::PARAGRAPH, "# "));
    assert!(s.doc().get(s.block(0)).unwrap().props.is_empty());
    let mut s = session(Limits { props: 0, ..Limits::default() });
    s.type_text("- ");
    assert_eq!((kind(&s, 0).as_str(), s.text(0).as_str()), (kinds::BULLETED, ""));
}

#[test]
fn a_prefix_before_a_very_long_text_fires() {
    let mut s = Session::new(1);
    let long = "żó👩‍👩‍👧 ".repeat(4_000);
    let doc = s.doc();
    assert!(s.run(cmd::insert_text(&doc, &s.selection, &long, None)));
    s.selection = Selection::caret(s.block(0), 0);
    s.type_text("> ");
    assert_eq!(kind(&s, 0), kinds::QUOTE);
    assert_eq!(s.text(0), long);
    assert!(s.undo());
    assert_eq!(s.text(0), format!("> {long}"));
}

#[test]
fn rules_fired_many_times_in_a_row_keep_every_block() {
    let mut s = Session::new(1);
    for round in 0..40 {
        s.type_text("---");
        s.type_text(["# ", "- ", "1. ", "[x] ", "> "][round % 5]);
        s.type_text("t");
        assert!(s.enter());
        // Enter in a list item or a quote makes another of its kind.
        let doc = s.doc();
        let here = s.selection.head().unwrap().block;
        if !doc.get(here).unwrap().kind.is(kinds::PARAGRAPH) {
            assert!(s.run(cmd::convert_block(&doc, &s.selection, kinds::PARAGRAPH, &Props::new())));
        }
    }
    let doc = s.doc();
    let count =
        |name: &str| doc.flat().iter().filter(|id| doc.get(**id).unwrap().kind.is(name)).count();
    assert_eq!(count(kinds::DIVIDER), 40);
    assert_eq!(count(kinds::HEADING), 8);
    assert_eq!(count(kinds::TODO), 8);
    assert_eq!(doc.len(), 81);
    let mut ids = doc.flat();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 81, "no block ID is used twice");
}

#[test]
fn rules_fired_on_two_replicas_at_once_converge() {
    for (left, right) in
        [("# ", "# "), ("# ", "- "), ("[x] ", "1. "), ("---", "> "), ("```", "---")]
    {
        let mut a = Session::new(1);
        let mut b = Session::join(&a, 2);
        a.type_text(left);
        b.type_text(right);
        sync(&mut a, &mut b);
        assert_eq!(a.markdown(), b.markdown(), "{left:?} and {right:?}");
        let (da, db) = (a.doc(), b.doc());
        assert_eq!(da.flat(), db.flat(), "{left:?} and {right:?}");
        for id in da.flat() {
            let (x, y) = (da.get(id).unwrap(), db.get(id).unwrap());
            assert_eq!(x.kind, y.kind, "{left:?} and {right:?}");
            assert_eq!(x.props, y.props, "{left:?} and {right:?}");
            assert_eq!(x.content.text(), y.content.text(), "{left:?} and {right:?}");
        }
        let last = da.get(*da.root().last().unwrap()).unwrap();
        assert!(last.content.has_text(), "{left:?} and {right:?}");
        // Both keep typing without a panic and still agree.
        a.type_text("a");
        b.type_text("b");
        sync(&mut a, &mut b);
        assert_eq!(a.markdown(), b.markdown(), "{left:?} and {right:?}");
    }
}

#[test]
fn a_paragraph_inside_a_quote_follows_the_rules() {
    let mut s = Session::new(1);
    s.type_text("> outer");
    s.enter();
    let inner = s.selection.head().unwrap().block;
    let doc = s.doc();
    if !doc.get(inner).unwrap().kind.is(kinds::PARAGRAPH) {
        assert!(s.run(cmd::convert_block(&doc, &s.selection, kinds::PARAGRAPH, &Props::new())));
    }
    assert!(s.tab());
    assert_eq!(s.doc().parent(inner), Some(s.block(0)));
    s.type_text("[ ] ");
    assert_eq!(kind(&s, 1), kinds::TODO);
    assert_eq!(s.doc().parent(inner), Some(s.block(0)), "it stays where it was");
    assert_eq!(s.selection, Selection::caret(inner, 0));
}
