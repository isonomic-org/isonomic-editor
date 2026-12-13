// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! HTML on the clipboard, as an app that reaches an HTML flavor uses
//! it: `selection_html` for a copy, `Command::PasteHtml` for a paste.

extern crate ui as gpui;

use isonomic_editor::model::{Position, Selection};
use isonomic_editor::{Command, Editor, Options};
use ui::TestAppContext;

fn editor(markdown: &str, read_only: bool, cx: &mut TestAppContext) -> Editor {
    cx.update(isonomic_editor::init);
    cx.update(|cx| Editor::from_markdown(markdown, Options::new(1).read_only(read_only), cx))
}

fn md(editor: &Editor, cx: &mut TestAppContext) -> String {
    cx.read(|cx| editor.markdown(cx))
}

fn paste(editor: &Editor, html: &str, cx: &mut TestAppContext) -> bool {
    cx.update(|cx| editor.run(Command::PasteHtml(html.into()), cx))
}

/// The caret at the end of the block at `index` in document order.
fn caret_at_end(editor: &Editor, index: usize, cx: &mut TestAppContext) {
    let doc = cx.read(|cx| editor.document(cx));
    let id = doc.flat()[index];
    let end = doc.get(id).unwrap().content.to_inline().text().len();
    cx.update(|cx| editor.select(Selection::caret(id, end), cx));
}

#[ui::test]
fn pasted_html_keeps_the_structure_and_marks_the_model_has(cx: &mut TestAppContext) {
    let a = editor("start\n", false, cx);
    caret_at_end(&a, 0, cx);
    let html = "<h2>Plan</h2><ul><li><b>Bold</b> item</li><li>Second</li></ul>\
                <p onclick=\"x()\">Kept <a href=\"javascript:x()\">text</a></p><script>gone()</script>";
    assert!(paste(&a, html, cx));
    assert_eq!(md(&a, cx), "start\n\n## Plan\n\n- **Bold** item\n- Second\n\nKept text\n");
    assert!(cx.update(|cx| a.run(Command::Undo, cx)), "the paste is one undo step");
    assert_eq!(md(&a, cx), "start\n");
}

#[ui::test]
fn one_line_of_html_goes_in_as_text(cx: &mut TestAppContext) {
    let a = editor("ab\n", false, cx);
    let id = cx.read(|cx| a.document(cx)).flat()[0];
    cx.update(|cx| a.select(Selection::caret(id, 1), cx));
    assert!(paste(&a, "<span style=\"font-style: italic\">x</span>", cx));
    assert_eq!(md(&a, cx), "a*x*b\n");
}

#[ui::test]
fn html_pasted_in_a_code_block_goes_in_as_its_text(cx: &mut TestAppContext) {
    let a = editor("```\ncode\n```\n", false, cx);
    caret_at_end(&a, 0, cx);
    assert!(paste(&a, "<p><b>one</b></p><p>two</p>", cx));
    assert_eq!(md(&a, cx), "```\ncodeone\ntwo\n```\n");
}

#[ui::test]
fn html_that_holds_nothing_pastes_nothing(cx: &mut TestAppContext) {
    let a = editor("start\n", false, cx);
    caret_at_end(&a, 0, cx);
    assert!(!paste(&a, "<script>x()</script><!-- nothing -->", cx));
    assert!(!paste(&a, "", cx));
    assert_eq!(md(&a, cx), "start\n");
}

#[ui::test]
fn a_read_only_editor_takes_no_paste(cx: &mut TestAppContext) {
    let a = editor("start\n", true, cx);
    caret_at_end(&a, 0, cx);
    assert!(!paste(&a, "<p>more</p>", cx));
    assert_eq!(md(&a, cx), "start\n");
}

#[ui::test]
fn the_selection_copies_as_html_that_pastes_back(cx: &mut TestAppContext) {
    let a = editor("# Title\n\n- **bold** and [link](https://example.com)\n", false, cx);
    let doc = cx.read(|cx| a.document(cx));
    let (first, last) = (doc.flat()[0], *doc.flat().last().unwrap());
    let end = doc.get(last).unwrap().content.to_inline().text().len();
    let (anchor, head) = (Position::new(first, 0), Position::new(last, end));
    cx.update(|cx| a.select(Selection::Text { anchor, head }, cx));
    let html = cx.update(|cx| a.selection_html(cx)).expect("something is selected");
    assert_eq!(
        html,
        "<h1>Title</h1>\n<ul>\n<li><strong>bold</strong> and \
         <a href=\"https://example.com\">link</a></li>\n</ul>\n"
    );
    let b = editor("\n", false, cx);
    caret_at_end(&b, 0, cx);
    assert!(paste(&b, &html, cx));
    assert_eq!(md(&b, cx), md(&a, cx));
}

#[ui::test]
fn html_pasted_over_selected_cells_goes_in_cell_by_cell(cx: &mut TestAppContext) {
    let a = editor("| a | b |\n| --- | --- |\n| c | d |\n", false, cx);
    let doc = cx.read(|cx| a.document(cx));
    let table = doc.flat()[0];
    let grid = doc.get(table).unwrap().content.table().unwrap().clone();
    let key = isonomic_editor::model::CellKey::new(grid.rows()[1], grid.columns()[0].id);
    cx.update(|cx| a.select(Selection::cell_caret(table, key, 0), cx));
    assert!(paste(&a, "<table><tr><td>x</td><td><b>y</b></td></tr></table>", cx));
    assert_eq!(md(&a, cx), "| a | b |\n| --- | --- |\n| x | **y** |\n");
}
