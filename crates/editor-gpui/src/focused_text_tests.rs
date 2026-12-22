// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use accesskit_consumer::Tree;
use ui::accesskit::{Tree as Root, TreeId, TreeUpdate};

use super::*;

const FIELD: NodeId = NodeId(1);

/// A tree as assistive technology reads it: a window with the field in
/// it, focused.
fn tree(text: &str, place: Option<Place<'_>>, selected: (usize, usize, bool)) -> Tree {
    let height = if place.is_some() { 10. } else { 0. };
    let runs = runs(text, place, height);
    let ids: Vec<NodeId> = (0..runs.len()).map(|ix| NodeId(10 + ix as u64)).collect();
    let (made, selection) = nodes(&runs, &ids, selected, height, 2.);
    let mut field = Node::new(Role::MultilineTextInput);
    field.set_children(ids.clone());
    field.set_text_selection(selection);
    let mut window = Node::new(Role::Window);
    window.set_children(vec![FIELD]);
    let mut all = vec![(NodeId(0), window), (FIELD, field)];
    all.extend(ids.into_iter().zip(made));
    let tree = Some(Root::new(NodeId(0)));
    Tree::new(TreeUpdate { nodes: all, tree, tree_id: TreeId::ROOT, focus: FIELD }, true)
}

/// The whole text, the selected text, and the line and the word at the
/// moving end, as assistive technology reads them.
fn read(tree: &Tree) -> (String, String, String, String) {
    let field = tree.state().focus().expect("the field has the focus");
    assert!(field.supports_text_ranges());
    let head = field.text_selection_focus().expect("a selection");
    let mut line = head.to_degenerate_range();
    if !head.is_line_start() {
        line.set_start(head.backward_to_line_start());
    }
    line.set_end(head.forward_to_line_end());
    let mut word = head.to_degenerate_range();
    if !head.is_word_start() {
        word.set_start(head.backward_to_word_start());
    }
    word.set_end(head.forward_to_word_end());
    let selected = field.text_selection().expect("a selection");
    (field.document_range().text(), selected.text(), line.text(), word.text())
}

fn strings(all: [&str; 4]) -> (String, String, String, String) {
    let [a, b, c, d] = all.map(str::to_owned);
    (a, b, c, d)
}

/// Five characters a line, ten wide and ten high.
fn wrapped(at: usize, above: bool) -> (f32, f32) {
    let (mut line, mut column) = (at / 5, at % 5);
    if above && column == 0 && line > 0 {
        (line, column) = (line - 1, 5);
    }
    (column as f32 * 10., line as f32 * 10.)
}

#[test]
fn the_text_and_the_caret_are_read() {
    let text = "First the milk.";
    assert_eq!(read(&tree(text, None, (6, 6, false))), strings([text, "", text, "the "]));
    assert_eq!(read(&tree(text, None, (0, 5, false))).1, "First");
    // A selection made backwards has its moving end first.
    let back = tree(text, None, (9, 6, false));
    assert_eq!(read(&back), strings([text, "the", text, "the "]));
}

#[test]
fn lines_are_told_apart() {
    let text = "one\ntwo\n";
    assert_eq!(read(&tree(text, None, (1, 1, false))), strings([text, "", "one\n", "one\n"]));
    assert_eq!(read(&tree(text, None, (5, 5, false))).2, "two\n");
    // After the last line break is an empty line.
    assert_eq!(read(&tree(text, None, (8, 8, false))).2, "");
    assert_eq!(read(&tree("", None, (0, 0, false))), strings(["", "", "", ""]));
}

#[test]
fn wrapped_lines_are_told_apart_and_placed() {
    let text = "abcdefgh";
    let below = tree(text, Some(&wrapped), (5, 5, false));
    assert_eq!(read(&below).2, "fgh", "at a wrap, the line below");
    let above = tree(text, Some(&wrapped), (5, 5, true));
    let ends = |tree: &Tree| {
        let field = tree.state().focus().unwrap();
        let head = field.text_selection_focus().unwrap();
        (head.is_line_start(), head.is_line_end())
    };
    assert_eq!(ends(&below), (true, false));
    assert_eq!(ends(&above), (false, true), "or the end of the one above");
    // The boxes of a selection over the wrap, at twice the scale.
    let both = tree(text, Some(&wrapped), (3, 6, false));
    let field = both.state().focus().unwrap();
    let boxes = field.text_selection().unwrap().bounding_boxes();
    let boxes: Vec<_> = boxes.iter().map(|b| (b.x0, b.y0, b.x1, b.y1)).collect();
    assert_eq!(boxes, [(60., 0., 100., 20.), (0., 20., 20., 40.)]);
}

#[test]
fn inline_code_does_not_start_a_line() {
    // Characters 2 and 3 sit a little lower, as inline code does.
    let lower = |at: usize, above: bool| {
        let (left, top) = wrapped(at, above);
        (left, if (2..4).contains(&at) { top + 2.6 } else { top })
    };
    let tree = tree("abcdefgh", Some(&lower), (0, 0, false));
    assert_eq!(read(&tree).2, "abcde");
}

#[test]
fn long_lines_and_characters_of_many_bytes() {
    // A line longer than a run stays one line, with its words whole.
    let text = "word ".repeat(200);
    let long = tree(&text, None, (600, 600, false));
    assert_eq!(read(&long), strings([&text, "", &text, "word "]));
    let across = tree(&text, None, (0, 700, false));
    assert_eq!(read(&across).1, text[..700]);
    // Characters are what a person sees as one.
    let text = "e\u{301}👨‍👩‍👧 and";
    let family = tree(text, None, (3, 3 + "👨‍👩‍👧".len(), false));
    assert_eq!(read(&family).1, "👨‍👩‍👧");
    // One of more than 255 bytes is cut, and what follows still lines up.
    let text = format!("a{} b", "\u{301}".repeat(200));
    let piled = tree(&text, None, (text.len() - 1, text.len(), false));
    assert_eq!(read(&piled).1, "b");
}
