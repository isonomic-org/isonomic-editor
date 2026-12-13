// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Equations in the view: a block typed with `$$`, its source edited
//! with the result drawn under it, and inline equations made and put
//! back with the equation key.

extern crate ui as gpui;

mod common;

use common::{blocks, keys, markdown, open, type_text};
use editor_gpui::atom_label;
use editor_model::equation_atom;
use ui::TestAppContext;

#[ui::test]
fn an_equation_block_is_typed_and_its_source_kept(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "");
    type_text(cx, "$$");
    type_text(cx, "x^2");
    keys(cx, "enter");
    type_text(cx, "+ 1");
    assert_eq!(markdown(&view, cx), "```math\nx^2\n+ 1\n```\n");
    let ids = blocks(&view, cx);
    assert!(
        view.read_with(cx, |view, _| view.leaf_bounds(ids[0]).is_some()),
        "its source is drawn"
    );
}

#[ui::test]
fn the_equation_key_makes_an_inline_equation_and_puts_it_back(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "so a^2 ok\n");
    keys(cx, "home right right right shift-right shift-right shift-right");
    keys(cx, "secondary-shift-e");
    assert_eq!(markdown(&view, cx), "so $`a^2`$ ok\n");
    keys(cx, "secondary-shift-e");
    assert_eq!(markdown(&view, cx), "so a^2 ok\n");
    keys(cx, "secondary-z");
    assert_eq!(markdown(&view, cx), "so $`a^2`$ ok\n", "one undo step");
}

#[test]
fn an_inline_equation_is_drawn_set_as_text() {
    assert_eq!(atom_label(&equation_atom(r"\alpha^2")), "α²");
    assert_eq!(atom_label(&equation_atom("")), "equation");
}
