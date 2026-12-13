// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Equations: the block, inline equations, their commands and how they
//! are written and read.

mod common;

use std::sync::Arc;

use common::Session;
use editor_blocks::standard_registry;
use editor_commands as cmd;
use editor_formats::{
    FormSet, MarkdownMode, from_markdown, to_html, to_markdown, to_markdown_with, to_plain_text,
    typeset_tex,
};
use editor_model::*;

fn read(markdown: &str) -> Document {
    from_markdown(markdown, Arc::new(standard_registry()), &mut SeqIds::new(1))
}

/// The sources of the inline equations of a block, in order.
fn equations(doc: &Document, id: BlockId) -> Vec<String> {
    let Content::Inline(text) = &doc.get(id).unwrap().content else { return Vec::new() };
    text.runs()
        .iter()
        .filter_map(|run| equation_of(run.atom.as_ref()?).map(str::to_owned))
        .collect()
}

#[test]
fn an_equation_block_round_trips_as_a_math_fence() {
    let markdown = "```math\n\\frac{a}{b} = c\n\\sum_k x_k\n```\n";
    let doc = read(markdown);
    let block = doc.get(doc.root()[0]).unwrap();
    assert_eq!(block.kind.as_str(), kinds::EQUATION);
    assert_eq!(block.content, Content::Plain("\\frac{a}{b} = c\n\\sum_k x_k".into()));
    assert_eq!(to_markdown(&doc), markdown);
    let readable = to_markdown_with(&doc, MarkdownMode::Readable, &FormSet::default());
    assert_eq!(readable, markdown);
    assert_eq!(to_plain_text(&doc), "\\frac{a}{b} = c\n\\sum_k x_k\n");
    let html = to_html(&doc);
    assert!(html.starts_with("<div data-block-type=\"equation\">\\[\\frac{a}{b} = c"), "{html}");
}

#[test]
fn a_code_block_in_the_language_math_stays_a_code_block() {
    let mut s = Session::new(1);
    s.type_text("```");
    s.type_text("x");
    let doc = s.doc();
    let id = doc.root()[0];
    assert!(s.run(cmd::set_prop(&doc, id, "language", "math".into())));
    let back = read(&to_markdown(&s.doc()));
    let block = back.get(back.root()[0]).unwrap();
    assert_eq!(block.kind.as_str(), kinds::CODE);
    assert_eq!(block.props.get("language"), Some(&PropValue::Text("math".into())));
}

#[test]
fn inline_equations_round_trip_between_dollar_signs() {
    let markdown = "Mass $`E = mc^2`$ and $``a`b``$ here\n";
    let doc = read(markdown);
    let id = doc.root()[0];
    assert_eq!(equations(&doc, id), ["E = mc^2", "a`b"]);
    assert_eq!(to_markdown(&doc), markdown);
    assert_eq!(to_plain_text(&doc), "Mass E = mc^2 and a`b here\n");
    assert!(to_html(&doc).contains("<span data-equation>\\(E = mc^2\\)</span>"));
}

#[test]
fn dollar_signs_in_text_stay_text() {
    for text in ["costs $5 or $6", "ends in $", "$ starts", "$`x` is code"] {
        let doc = read(&format!("{text}\n"));
        let id = doc.root()[0];
        assert!(equations(&doc, id).is_empty(), "{text}");
        let back = read(&to_markdown(&doc));
        assert_eq!(
            back.get(back.root()[0]).unwrap().content.text(),
            doc.get(id).unwrap().content.text()
        );
    }
    // Text ending in a dollar sign before code, and code before text
    // starting with one, read back as written, not as an equation.
    let mut s = Session::new(1);
    s.type_text("a$");
    let doc = s.doc();
    let id = doc.root()[0];
    let tx = Transaction::new(Intent::Command).op(Op::ReplaceText {
        id,
        range: 2..2,
        with: InlineText::styled("x", Marks::default().with(Mark::Code)),
    });
    assert!(s.run(Some(tx)));
    let tx = Transaction::new(Intent::Command).op(Op::ReplaceText {
        id,
        range: 3..3,
        with: InlineText::plain("$b"),
    });
    assert!(s.run(Some(tx)));
    let doc = s.doc();
    let back = read(&to_markdown(&doc));
    assert!(equations(&back, back.root()[0]).is_empty(), "{}", to_markdown(&doc));
    assert_eq!(back.get(back.root()[0]).unwrap().content.text(), "a$x$b");
}

#[test]
fn selected_text_becomes_an_inline_equation_and_its_source_changes() {
    let mut s = Session::new(1);
    s.type_text("area x^2 here");
    let id = s.doc().root()[0];
    s.selection = Selection::Text { anchor: Position::new(id, 5), head: Position::new(id, 8) };
    assert!(s.run(cmd::inline_equation(&s.doc(), &s.selection)));
    let doc = s.doc();
    assert_eq!(equations(&doc, id), ["x^2"]);
    assert_eq!(doc.get(id).unwrap().content.text(), "area \u{FFFC} here");
    let at = Position::new(id, 5);
    assert_eq!(cmd::equation_at(&doc, at).as_deref(), Some("x^2"));
    assert_eq!(s.selection, Selection::caret(id, 5 + ATOM_CHAR.len_utf8()));

    assert!(s.run(cmd::set_equation(&s.doc(), at, "y^3")));
    assert_eq!(equations(&s.doc(), id), ["y^3"]);
    assert!(cmd::set_equation(&s.doc(), at, "y^3").is_none(), "unchanged");
    assert!(cmd::set_equation(&s.doc(), Position::new(id, 0), "z").is_none(), "no equation");
    // One undo step each.
    s.undo();
    assert_eq!(equations(&s.doc(), id), ["x^2"]);
    s.undo();
    assert!(equations(&s.doc(), id).is_empty());
    assert_eq!(s.doc().get(id).unwrap().content.text(), "area x^2 here");

    // At the caret, an empty one; an empty source removes it.
    s.redo();
    s.selection = Selection::caret(id, 0);
    assert!(s.run(cmd::inline_equation(&s.doc(), &s.selection)));
    assert_eq!(equations(&s.doc(), id), ["", "x^2"]);
    assert!(s.run(cmd::set_equation(&s.doc(), Position::new(id, 0), " ")));
    assert_eq!(equations(&s.doc(), id), ["x^2"]);
}

#[test]
fn inline_equations_are_refused_where_they_cannot_go() {
    let doc = read("```\ncode\n```\n\none\n\ntwo\n");
    let [code, one, two] = doc.root()[..] else { panic!("three blocks") };
    let range = |a: Position, b: Position| Selection::Text { anchor: a, head: b };
    assert!(cmd::inline_equation(&doc, &Selection::caret(code, 1)).is_none(), "plain text");
    let across = range(Position::new(one, 0), Position::new(two, 1));
    assert!(cmd::inline_equation(&doc, &across).is_none(), "across blocks");
    assert!(cmd::inline_equation(&doc, &Selection::Blocks(vec![one])).is_none());
    let long = read(&format!("{}\n", "x".repeat(MOST_TEX_BYTES + 1)));
    let id = long.root()[0];
    let all = range(Position::new(id, 0), Position::new(id, MOST_TEX_BYTES + 1));
    assert!(cmd::inline_equation(&long, &all).is_none(), "too long");
}

#[test]
fn two_dollar_signs_start_an_equation_block() {
    let mut s = Session::new(1);
    s.type_text("$$");
    let doc = s.doc();
    let block = doc.get(doc.root()[0]).unwrap();
    assert_eq!(block.kind.as_str(), kinds::EQUATION);
    assert!(block.content.text().is_empty());
    s.type_text("x^2");
    assert_eq!(s.doc().get(doc.root()[0]).unwrap().content.text(), "x^2");
    // The menu has it too.
    let found = editor_blocks::Specs::standard().search("math");
    assert_eq!(found.first().map(|entry| entry.kind), Some(kinds::EQUATION));
}

#[test]
fn equations_are_set_as_text_for_the_view() {
    assert_eq!(typeset_tex(r"a^2 + b^2 = c^2"), "a² + b² = c²");
    assert_eq!(typeset_tex(r"\forall x \in \mathbb{N}"), "∀ x ∈ ℕ");
}

#[test]
fn the_equation_key_makes_an_equation_and_puts_its_source_back() {
    let mut s = Session::new(1);
    s.type_text("so a+b ok");
    let id = s.doc().root()[0];
    s.selection = Selection::Text { anchor: Position::new(id, 3), head: Position::new(id, 6) };
    assert!(s.run(cmd::toggle_inline_equation(&s.doc(), &s.selection)));
    assert_eq!(equations(&s.doc(), id), ["a+b"]);
    // The caret is after it: the key puts the source back, selected.
    assert!(s.run(cmd::toggle_inline_equation(&s.doc(), &s.selection)));
    assert!(equations(&s.doc(), id).is_empty());
    assert_eq!(s.doc().get(id).unwrap().content.text(), "so a+b ok");
    let edited = Selection::Text { anchor: Position::new(id, 3), head: Position::new(id, 6) };
    assert_eq!(s.selection, edited);
    // Edited and turned back.
    s.type_text("c^2");
    s.selection = Selection::Text { anchor: Position::new(id, 3), head: Position::new(id, 6) };
    assert!(s.run(cmd::toggle_inline_equation(&s.doc(), &s.selection)));
    assert_eq!(equations(&s.doc(), id), ["c^2"]);
    // With the caret before it, or the equation selected, too.
    s.selection = Selection::caret(id, 3);
    let tx = cmd::toggle_inline_equation(&s.doc(), &s.selection).unwrap();
    assert!(matches!(tx.ops[..], [Op::ReplaceText { .. }]));
    let width = ATOM_CHAR.len_utf8();
    let atom = Selection::Text { anchor: Position::new(id, 3), head: Position::new(id, 3 + width) };
    assert!(s.run(cmd::toggle_inline_equation(&s.doc(), &atom)));
    assert_eq!(s.doc().get(id).unwrap().content.text(), "so c^2 ok");
}
